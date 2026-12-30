//! Persistence for the catalog's `track_labels` and `label_events` tables.
//!
//! Every label write goes through here, named for what it means: a label is
//! seeded, the user assigns or rates one, the model suggests one. Each fit
//! written is also appended to the label history. Other contexts never write
//! label rows themselves.

use anyhow::{Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use std::collections::{BTreeMap, HashMap};

use crate::catalog::genre_write_queue::GenreWriteQueue;
use crate::catalog::labels::{EventSource, Example, Fit, Label, LabelExamples, Provenance};
use crate::catalog::repository::{CatalogRepository, SHOWN};
use crate::catalog::tag_names::TagNames;
use crate::catalog::track::{AudioSource, TrackId};

/// What holding a playlist member as a positive example did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Membership {
    Seeded,
    /// An unrated or withdrawn row took the seed fit.
    Raised,
    Kept,
    /// The track holds a partly or negative fit for the label.
    Conflict,
}

/// Reads and writes labels over a borrowed connection. Pass a transaction
/// (which derefs to a connection) to fold writes into a larger unit of work.
pub struct LabelRepository<'a> {
    conn: &'a Connection,
}

impl<'a> LabelRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Tracks holding a positive fit for `label`, present or not.
    pub fn positive_tracks(&self, label: &str) -> Result<Vec<TrackId>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id FROM track_labels WHERE label = ?1 AND fit >= 4 ORDER BY track_id",
        )?;
        let rows = stmt.query_map([label], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Tracks rated as belonging only partly to `label`, present or not.
    pub fn partly_tracks(&self, label: &str) -> Result<Vec<TrackId>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id FROM track_labels WHERE label = ?1 AND fit = 3 ORDER BY track_id",
        )?;
        let rows = stmt.query_map([label], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// How many suggested labels nobody has rated yet, on shown tracks.
    pub fn unanswered_suggestions(&self) -> Result<usize> {
        let sql = format!(
            "SELECT COUNT(*) FROM track_labels l
             INNER JOIN tracks t ON t.id = l.track_id
             WHERE {SHOWN} AND l.fit IS NULL AND l.provenance = 'suggested'"
        );
        let count: i64 = self.conn.query_row(&sql, [], |row| row.get(0))?;
        Ok(count as usize)
    }

    /// A track's labels. A label counts as reviewed when its latest event
    /// came from the user.
    pub fn labels_for(&self, track_id: TrackId) -> Result<Vec<Label>> {
        let mut stmt = self.conn.prepare(
            "SELECT l.label, l.provenance, l.fit,
                    (SELECT e.source FROM label_events e
                     WHERE e.track_id = l.track_id AND e.label = l.label
                     ORDER BY e.at DESC, e.id DESC LIMIT 1) = 'user'
             FROM track_labels l WHERE l.track_id = ?1 ORDER BY l.label",
        )?;
        let rows = stmt.query_map(params![track_id], |row| {
            let provenance: String = row.get(1)?;
            Ok(Label {
                name: row.get(0)?,
                provenance: Provenance::from_column(&provenance),
                fit: Fit::from_column(row.get(2)?),
                reviewed: row.get::<_, Option<bool>>(3)?.unwrap_or(false),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every label any track has a row for, in the order the labels first appeared.
    pub fn labels_in_creation_order(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT label FROM track_labels GROUP BY label ORDER BY MIN(created_at), MIN(rowid)",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The same labels, the one the user rated latest first and those the user
    /// never rated last. Ratings from playlists and genres do not count.
    pub fn labels_rated_latest_first(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT held.label
             FROM (SELECT label, MIN(created_at) AS first_held FROM track_labels GROUP BY label) held
             LEFT JOIN (
                 SELECT label, MAX(at) AS rated_at, MAX(id) AS event FROM label_events
                 WHERE source = 'user' GROUP BY label
             ) rated ON rated.label = held.label
             ORDER BY rated.rated_at DESC NULLS LAST, rated.event DESC, held.first_held DESC, held.label",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every label any track has held, including ones no track holds now.
    pub fn labels_ever_held(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT label FROM label_events GROUP BY label
             UNION SELECT label FROM track_labels GROUP BY label
             UNION SELECT name FROM retired_tags",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Seed `label` on a track when the label is first generated: an
    /// `original` row at the seed fit. A pair that already has a row keeps it
    /// untouched, so re-importing a labels file never undoes a judgment.
    /// Returns whether a row was created.
    pub fn seed(&self, track_id: TrackId, label: &str) -> Result<bool> {
        self.atomically(|| {
            let inserted =
                self.insert_label(track_id, label, Provenance::Original, Some(Fit::SEED))?;
            if inserted {
                self.record_event(track_id, label, Fit::SEED, EventSource::Seed)?;
            }
            Ok(inserted)
        })
    }

    /// The user adds `label` to a track. A pair that already has a row (a
    /// suggestion, say) keeps its provenance and takes the fit.
    /// A name saved as a sound tag cannot also be a personal tag.
    pub fn assign(&self, track_id: TrackId, label: &str, fit: Fit) -> Result<()> {
        self.reject_sound_tag_name(label)?;
        self.atomically(|| {
            if !self.insert_label(track_id, label, Provenance::Assigned, Some(fit))? {
                self.set_fit(track_id, label, fit)?;
            }
            self.record_event(track_id, label, fit, EventSource::User)
        })
    }

    fn reject_sound_tag_name(&self, label: &str) -> Result<()> {
        let taken: Option<String> = self
            .conn
            .query_row(
                "SELECT term FROM sound_tags WHERE lower(term) = lower(?1)",
                [label],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(term) = taken {
            bail!("The name \"{term}\" is taken by a sound tag");
        }
        Ok(())
    }

    /// The user rates an existing label. Always recorded, even when the fit is
    /// unchanged: confirming a fit is a review.
    pub fn rate(&self, track_id: TrackId, label: &str, fit: Fit) -> Result<()> {
        self.atomically(|| {
            if !self.set_fit(track_id, label, fit)? {
                bail!("Track {track_id} has no '{label}' label to rate");
            }
            self.record_event(track_id, label, fit, EventSource::User)
        })
    }

    /// The user rates a track for several labels at once. All of the ratings
    /// are saved, or none.
    pub fn rate_together(&self, track_id: TrackId, ratings: &[(String, Fit)]) -> Result<()> {
        self.atomically(|| {
            ratings
                .iter()
                .try_for_each(|(label, fit)| self.assign(track_id, label, *fit))
        })
    }

    /// The user rates several tracks for one label, after withdrawing their
    /// latest rating of the tracks in `withdrawn`. All of it is saved, or none.
    pub fn rate_tracks(
        &self,
        label: &str,
        withdrawn: &[TrackId],
        ratings: &[(TrackId, Fit)],
    ) -> Result<()> {
        self.atomically(|| {
            for &track_id in withdrawn {
                self.undo_rating(track_id, label)?;
            }
            ratings
                .iter()
                .try_for_each(|&(track_id, fit)| self.assign(track_id, label, fit))
        })
    }

    /// Withdraw the user's latest rating of each of `labels`, all or none.
    pub fn undo_ratings(&self, track_id: TrackId, labels: &[String]) -> Result<()> {
        self.atomically(|| {
            labels
                .iter()
                .try_for_each(|label| self.undo_rating(track_id, label).map(drop))
        })
    }

    /// Withdraw the user's latest rating of a pair, putting the pair back as
    /// it was before: its earlier fit, an unrated suggestion, or no row.
    /// The withdrawal is recorded in the label history, so the history keeps
    /// the rating it withdrew. Returns the fit the pair has again.
    pub fn undo_rating(&self, track_id: TrackId, label: &str) -> Result<Option<Fit>> {
        self.atomically(|| {
            let latest_fits = self.latest_two_fits(track_id, label)?;
            if latest_fits.is_empty() {
                bail!("Track {track_id} has no rating of '{label}' to undo");
            }
            let restored = match latest_fits.get(1).copied() {
                // Only an undone rating leaves the user's own row without a fit.
                Some(None) if self.has_provenance(track_id, label, Provenance::Assigned)? => {
                    self.remove_row(track_id, label)?;
                    None
                }
                Some(earlier) => {
                    self.restore_fit(track_id, label, earlier)?;
                    earlier
                }
                None if self.has_provenance(track_id, label, Provenance::Suggested)? => {
                    self.restore_fit(track_id, label, None)?;
                    None
                }
                None => {
                    self.remove_row(track_id, label)?;
                    None
                }
            };
            self.append_event(track_id, label, restored, EventSource::User)?;
            Ok(restored)
        })
    }

    /// The model suggests `label` for a track. Declined when the pair already
    /// has a row: whatever is there was put there first, and a rated row is
    /// already the answer. Returns whether the suggestion was stored.
    pub fn suggest(&self, track_id: TrackId, label: &str) -> Result<bool> {
        // A deleted or renamed tag is not brought back by an older model.
        if TagNames::new(self.conn).is_retired(label)? {
            return Ok(false);
        }
        self.insert_label(track_id, label, Provenance::Suggested, None)
    }

    /// Sync holds a training playlist's member as a positive example of
    /// `label`: seeded when it has no row, raised when the row has no fit,
    /// kept when already positive. A partly or negative fit is a
    /// judgment membership does not override; it is returned as a conflict.
    pub fn hold_membership(&self, track_id: TrackId, label: &str) -> Result<Membership> {
        let fit: Option<Option<i64>> = self
            .conn
            .query_row(
                "SELECT fit FROM track_labels WHERE track_id = ?1 AND label = ?2",
                params![track_id, label],
                |row| row.get(0),
            )
            .optional()?;
        self.atomically(|| match fit {
            None => {
                self.insert_label(track_id, label, Provenance::Original, Some(Fit::SEED))?;
                self.append_event(track_id, label, Some(Fit::SEED), EventSource::Sync)?;
                Ok(Membership::Seeded)
            }
            Some(None) => {
                self.set_fit(track_id, label, Fit::SEED)?;
                self.append_event(track_id, label, Some(Fit::SEED), EventSource::Sync)?;
                Ok(Membership::Raised)
            }
            Some(Some(fit))
                if Fit::from_column(Some(fit)).map(Fit::role) == Some(Example::Positive) =>
            {
                Ok(Membership::Kept)
            }
            Some(Some(_)) => Ok(Membership::Conflict),
        })
    }

    /// Sync withdraws a positive fit because the track left the label's
    /// training playlist. The row stays, without a fit, so its provenance
    /// survives; the history keeps the fit it held. Negative and absent fits
    /// are not membership's to change. Returns whether a fit was withdrawn.
    pub fn withdraw_positive(&self, track_id: TrackId, label: &str) -> Result<bool> {
        self.atomically(|| {
            let withdrawn = self.conn.execute(
                "UPDATE track_labels SET fit = NULL
                 WHERE track_id = ?1 AND label = ?2 AND fit >= 4",
                params![track_id, label],
            )? > 0;
            if withdrawn {
                self.append_event(track_id, label, None, EventSource::Sync)?;
            }
            Ok(withdrawn)
        })
    }

    /// Withdraw a suggestion nobody has rated. Rated rows and rows of any
    /// other provenance are never removed. Returns whether a row was removed.
    pub fn withdraw_unrated_suggestion(&self, track_id: TrackId, label: &str) -> Result<bool> {
        let removed = self.conn.execute(
            "DELETE FROM track_labels
             WHERE track_id = ?1 AND label = ?2 AND provenance = 'suggested' AND fit IS NULL",
            params![track_id, label],
        )?;
        Ok(removed > 0)
    }

    /// The training set: every track with a fit for any label, with its
    /// examples and the labels it has an unrated row for. Fits are read as
    /// they stood at `as_of` when given (a normalized time, see
    /// [`Self::normalize_time`]), otherwise as they are now.
    pub fn training_set(&self, as_of: Option<&str>) -> Result<Vec<(AudioSource, LabelExamples)>> {
        let fits = match as_of {
            Some(at) => self.fits_as_of(at)?,
            None => self.current_fits()?,
        };

        let mut by_track: BTreeMap<TrackId, LabelExamples> = BTreeMap::new();
        for (track_id, label, fit) in fits {
            by_track.entry(track_id).or_default().add(label, fit);
        }
        by_track.retain(|_, examples| examples.has_rated_label());

        let sources: HashMap<TrackId, AudioSource> = CatalogRepository::new(self.conn)
            .audio_sources()?
            .into_iter()
            .map(|source| (source.id, source))
            .collect();
        Ok(by_track
            .into_iter()
            .filter_map(|(id, examples)| sources.get(&id).cloned().map(|s| (s, examples)))
            .collect())
    }

    /// Labels with any fit change after `at`: their training examples differ
    /// from those a model trained at `at` saw.
    pub fn labels_changed_since(&self, at: &str) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT DISTINCT label FROM label_events WHERE at > ?1 ORDER BY label")?;
        let rows = stmt.query_map([at], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Normalize a user-supplied time (`2026-03-01`, `2026-03-01 12:00`) to
    /// the form events are stored in, rejecting one SQLite cannot read.
    pub fn normalize_time(&self, at: &str) -> Result<String> {
        let normalized: Option<String> =
            self.conn
                .query_row("SELECT datetime(?1)", [at], |row| row.get(0))?;
        normalized.ok_or_else(|| anyhow!("Not a date or time: '{at}'"))
    }

    /// The current time, in the form events are stored in.
    pub fn now(&self) -> Result<String> {
        Ok(self
            .conn
            .query_row("SELECT datetime('now')", [], |row| row.get(0))?)
    }

    fn current_fits(&self) -> Result<Vec<(TrackId, String, Option<Fit>)>> {
        self.query_fits("SELECT track_id, label, fit FROM track_labels", [])
    }

    /// Each pair's fit as of its latest event at or before `at`. A pair whose
    /// latest event is a withdrawal has no fit, and neither has a suggestion
    /// that was waiting to be rated then.
    fn fits_as_of(&self, at: &str) -> Result<Vec<(TrackId, String, Option<Fit>)>> {
        self.query_fits(
            "SELECT e.track_id, e.label, e.fit
             FROM label_events e
             WHERE e.id = (
                 SELECT e2.id FROM label_events e2
                 WHERE e2.track_id = e.track_id AND e2.label = e.label AND e2.at <= ?1
                 ORDER BY e2.at DESC, e2.id DESC LIMIT 1
             )
             UNION ALL
             SELECT l.track_id, l.label, NULL
             FROM track_labels l
             WHERE l.provenance = 'suggested' AND l.created_at <= ?1
               AND NOT EXISTS (
                   SELECT 1 FROM label_events e
                   WHERE e.track_id = l.track_id AND e.label = l.label AND e.at <= ?1
               )",
            [at],
        )
    }

    fn query_fits<P: rusqlite::Params>(
        &self,
        sql: &str,
        params: P,
    ) -> Result<Vec<(TrackId, String, Option<Fit>)>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params, |row| {
            Ok((row.get(0)?, row.get(1)?, Fit::from_column(row.get(2)?)))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn insert_label(
        &self,
        track_id: TrackId,
        label: &str,
        provenance: Provenance,
        fit: Option<Fit>,
    ) -> Result<bool> {
        let inserted = self.conn.execute(
            "INSERT OR IGNORE INTO track_labels (track_id, label, provenance, fit)
             VALUES (?1, ?2, ?3, ?4)",
            params![track_id, label, provenance.as_str(), fit.map(Fit::value)],
        )?;
        if provenance != Provenance::Suggested {
            // A name given up is a tag again once a song is given it.
            TagNames::new(self.conn).unretire(label)?;
        }
        Ok(inserted > 0)
    }

    /// The pair's latest event in the label history.
    pub fn latest_rating(&self, track_id: TrackId, label: &str) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM label_events WHERE track_id = ?1 AND label = ?2
                 ORDER BY at DESC, id DESC LIMIT 1",
                params![track_id, label],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// The fits a pair's last two events recorded, newest first; `None` for an
    /// event that held no fit. Shorter when there are fewer events.
    fn latest_two_fits(&self, track_id: TrackId, label: &str) -> Result<Vec<Option<Fit>>> {
        let mut stmt = self.conn.prepare(
            "SELECT fit FROM label_events WHERE track_id = ?1 AND label = ?2
             ORDER BY at DESC, id DESC LIMIT 2",
        )?;
        let fits = stmt
            .query_map(params![track_id, label], |row| {
                Ok(Fit::from_column(row.get(0)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(fits)
    }

    fn has_provenance(
        &self,
        track_id: TrackId,
        label: &str,
        provenance: Provenance,
    ) -> Result<bool> {
        let matches: Option<bool> = self
            .conn
            .query_row(
                "SELECT provenance = ?3 FROM track_labels WHERE track_id = ?1 AND label = ?2",
                params![track_id, label, provenance.as_str()],
                |row| row.get(0),
            )
            .optional()?;
        Ok(matches.unwrap_or(false))
    }

    fn restore_fit(&self, track_id: TrackId, label: &str, fit: Option<Fit>) -> Result<()> {
        self.conn.execute(
            "UPDATE track_labels SET fit = ?3 WHERE track_id = ?1 AND label = ?2",
            params![track_id, label, fit.map(Fit::value)],
        )?;
        Ok(())
    }

    fn remove_row(&self, track_id: TrackId, label: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM track_labels WHERE track_id = ?1 AND label = ?2",
            params![track_id, label],
        )?;
        Ok(())
    }

    fn set_fit(&self, track_id: TrackId, label: &str, fit: Fit) -> Result<bool> {
        let updated = self.conn.execute(
            "UPDATE track_labels SET fit = ?3 WHERE track_id = ?1 AND label = ?2",
            params![track_id, label, fit.value()],
        )?;
        Ok(updated > 0)
    }

    fn record_event(
        &self,
        track_id: TrackId,
        label: &str,
        fit: Fit,
        source: EventSource,
    ) -> Result<()> {
        self.append_event(track_id, label, Some(fit), source)
    }

    fn append_event(
        &self,
        track_id: TrackId,
        label: &str,
        fit: Option<Fit>,
        source: EventSource,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO label_events (track_id, label, fit, source) VALUES (?1, ?2, ?3, ?4)",
            params![track_id, label, fit.map(Fit::value), source.as_str()],
        )?;
        // Whatever changed the label, the song's file genre must follow.
        GenreWriteQueue::new(self.conn).enqueue(track_id)
    }

    /// Run `write` atomically, inside a caller's transaction or standing alone.
    fn atomically<T>(&self, write: impl FnOnce() -> Result<T>) -> Result<T> {
        if self.conn.is_autocommit() {
            self.within_own_transaction(write)
        } else {
            self.within_savepoint(write)
        }
    }

    /// Takes the write lock before `write` reads anything. SQLite refuses,
    /// rather than waits for, a transaction that reads first and then finds
    /// another connection writing.
    fn within_own_transaction<T>(&self, write: impl FnOnce() -> Result<T>) -> Result<T> {
        let transaction = Transaction::new_unchecked(self.conn, TransactionBehavior::Immediate)?;
        let value = write()?;
        transaction.commit()?;
        Ok(value)
    }

    fn within_savepoint<T>(&self, write: impl FnOnce() -> Result<T>) -> Result<T> {
        self.conn.execute_batch("SAVEPOINT label_write")?;
        match write() {
            Ok(value) => {
                self.conn.execute_batch("RELEASE label_write")?;
                Ok(value)
            }
            Err(error) => {
                self.conn
                    .execute_batch("ROLLBACK TO label_write; RELEASE label_write")?;
                Err(error)
            }
        }
    }
}

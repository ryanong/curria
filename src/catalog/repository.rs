//! Persistence for the catalog's tables: `tracks`, `track_labels` and
//! `label_events`.
//!
//! Every label write goes through here, named for what it means: a label is
//! seeded, the user assigns or rates one, the model suggests one. Each fit
//! written is also appended to the label history. Other contexts never write
//! label rows themselves.

use anyhow::{Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior, params};
use std::collections::{BTreeMap, HashMap};

use crate::catalog::song_key::SongKey;
use crate::catalog::genre_write_queue::GenreWriteQueue;
use crate::catalog::labels::{EventSource, Example, Fit, Label, LabelExamples, Provenance};
use crate::catalog::tag_names::TagNames;
use crate::catalog::track::{AudioSource, Track, TrackId, TrackTags};
use crate::catalog::track_metadata::TrackMetadata;

/// Columns of `tracks`, in the order [`row_to_track`] expects them.
const TRACK_COLUMNS: &[&str] = &[
    "id",
    "path",
    "title",
    "artist",
    "album",
    "album_artist",
    "composer",
    "genre",
    "year",
    "track_number",
    "disc_number",
    "bpm",
    "key",
    "rating",
    "custom_tags",
    "color_label",
    "play_count",
    "duration_secs",
    "file_hash",
];

/// The catalog's published read view — the only `tracks` columns another
/// context may read, in the order [`row_to_audio_source`] expects them.
pub(crate) const AUDIO_SOURCE_COLUMNS: &str = "t.id, t.path, t.duration_secs";

/// The condition every other context's track query applies: a track the
/// last sync no longer found in the home keeps its data but takes no part.
pub(crate) const PRESENT_IN_HOME: &str = "t.present_in_home = 1";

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

/// What syncing one track did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutcome {
    Added,
    /// Already in the catalog and present.
    Matched,
    /// Was absent from the home and is back.
    Restored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncedTrack {
    pub id: TrackId,
    pub outcome: SyncOutcome,
}

/// Reads and writes the catalog over a borrowed connection. Pass a
/// transaction (which derefs to a connection) to fold writes into a larger
/// unit of work.
pub struct CatalogRepository<'a> {
    conn: &'a Connection,
}

impl<'a> CatalogRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// When the song joined the library, as SQLite wrote it (UTC).
    pub fn added_at(&self, track_id: TrackId) -> Result<String> {
        Ok(self.conn.query_row(
            "SELECT created_at FROM tracks WHERE id = ?1",
            params![track_id],
            |row| row.get(0),
        )?)
    }

    // ── Tracks ──────────────────────────────────────────────────────────

    /// Insert or update a track from imported metadata.
    ///
    /// Absent values are left absent: `COALESCE` keeps whatever is already
    /// stored, and nothing is imputed for a missing tag.
    pub fn upsert_track(&self, meta: &TrackMetadata) -> Result<TrackId> {
        self.conn.execute(
            "INSERT INTO tracks (path, title, artist, album, album_artist, composer, genre, year,
                                 track_number, disc_number, bpm, key, rating, custom_tags,
                                 color_label, play_count, duration_secs)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT(path) DO UPDATE SET
                title        = COALESCE(excluded.title, tracks.title),
                artist       = COALESCE(excluded.artist, tracks.artist),
                album        = COALESCE(excluded.album, tracks.album),
                album_artist = COALESCE(excluded.album_artist, tracks.album_artist),
                composer     = COALESCE(excluded.composer, tracks.composer),
                genre        = COALESCE(excluded.genre, tracks.genre),
                year         = COALESCE(excluded.year, tracks.year),
                track_number = COALESCE(excluded.track_number, tracks.track_number),
                disc_number  = COALESCE(excluded.disc_number, tracks.disc_number),
                bpm          = COALESCE(excluded.bpm, tracks.bpm),
                key          = COALESCE(excluded.key, tracks.key),
                rating       = COALESCE(excluded.rating, tracks.rating),
                custom_tags  = COALESCE(excluded.custom_tags, tracks.custom_tags),
                color_label  = COALESCE(excluded.color_label, tracks.color_label),
                play_count   = COALESCE(excluded.play_count, tracks.play_count),
                duration_secs = COALESCE(excluded.duration_secs, tracks.duration_secs),
                updated_at   = datetime('now')",
            params![
                meta.path,
                meta.title,
                meta.artist,
                meta.album,
                meta.album_artist,
                meta.composer,
                meta.genre,
                meta.year,
                meta.track_number,
                meta.disc_number,
                meta.bpm,
                meta.key,
                meta.rating,
                meta.custom_tags
                    .as_ref()
                    .map(|t| serde_json::to_string(t).unwrap_or_default()),
                meta.color_label,
                meta.play_count,
                meta.duration_secs,
            ],
        )?;

        let id = self.conn.query_row(
            "SELECT id FROM tracks WHERE path = ?1",
            params![meta.path],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    /// The id of the track at `path`, if the library has one.
    pub fn track_id_at(&self, path: &str) -> Result<Option<TrackId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM tracks WHERE path = ?1",
                params![path],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Record the hash of a track's file, as measured when it was ingested.
    /// Record a track the home holds: matched by its home ID, else by path,
    /// else added. A match by ID takes the home's current path, so a file the
    /// home relocated keeps its row and everything derived from it.
    pub fn sync_track(&self, home_id: &str, meta: &TrackMetadata) -> Result<SyncedTrack> {
        let by_home_id: Option<(TrackId, String, bool)> = self
            .conn
            .query_row(
                "SELECT id, path, present_in_home FROM tracks WHERE home_track_id = ?1",
                [home_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let outcome = match by_home_id {
            Some((id, path, present)) => {
                if path != meta.path {
                    self.conn.execute(
                        "UPDATE tracks SET path = ?2 WHERE id = ?1",
                        params![id, meta.path],
                    )?;
                }
                if present {
                    SyncOutcome::Matched
                } else {
                    SyncOutcome::Restored
                }
            }
            None if self.track_id_at(&meta.path)?.is_some() => SyncOutcome::Matched,
            None => SyncOutcome::Added,
        };
        let id = self.upsert_track(meta)?;
        self.conn.execute(
            "UPDATE tracks SET home_track_id = ?2, present_in_home = 1 WHERE id = ?1",
            params![id, home_id],
        )?;
        Ok(SyncedTrack { id, outcome })
    }

    /// Mark every present track not in `seen` as absent from the home,
    /// returning how many were.
    /// Whether the home held the song at the last sync.
    pub fn is_present(&self, track_id: TrackId) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT present_in_home = 1 FROM tracks WHERE id = ?1",
            [track_id],
            |row| row.get(0),
        )?)
    }

    pub fn mark_absent_except(&self, seen: &std::collections::HashSet<TrackId>) -> Result<usize> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM tracks WHERE present_in_home = 1")?;
        let present: Vec<TrackId> = stmt
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut marked = 0;
        for id in present.into_iter().filter(|id| !seen.contains(id)) {
            marked += self
                .conn
                .execute("UPDATE tracks SET present_in_home = 0 WHERE id = ?1", [id])?;
        }
        Ok(marked)
    }

    /// The track the home knows as `home_id`, if present.
    pub fn track_id_for_home_id(&self, home_id: &str) -> Result<Option<TrackId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM tracks WHERE home_track_id = ?1 AND present_in_home = 1",
                [home_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Tracks holding a positive fit for `label`, present or not.
    pub fn positive_tracks(&self, label: &str) -> Result<Vec<TrackId>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id FROM track_labels WHERE label = ?1 AND fit >= 4 ORDER BY track_id",
        )?;
        let rows = stmt.query_map([label], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The ID the home knows a track by, if it has been synced.
    pub fn home_track_id(&self, track_id: TrackId) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT home_track_id FROM tracks WHERE id = ?1",
                [track_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Drop every track's home identity, so the next sync against a newly
    /// chosen home matches tracks by path.
    pub fn forget_home_identities(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET home_track_id = NULL, present_in_home = 1",
            [],
        )?;
        Ok(())
    }

    /// The genre field as it was last read from, or written to, the file.
    pub fn set_genre(&self, track_id: TrackId, genre: &str) -> Result<()> {
        let genre = Some(genre).filter(|genre| !genre.is_empty());
        self.conn.execute(
            "UPDATE tracks SET genre = ?2 WHERE id = ?1",
            params![track_id, genre],
        )?;
        Ok(())
    }

    pub fn record_file_hash(&self, track_id: TrackId, hash: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET file_hash = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![hash, track_id],
        )?;
        Ok(())
    }

    /// Remove a track from the database (but NOT from disk). Its rows in every
    /// other context go with it through `ON DELETE CASCADE`.
    pub fn remove_track(&self, track_id: TrackId) -> Result<()> {
        self.conn
            .execute("DELETE FROM tracks WHERE id = ?1", params![track_id])?;
        Ok(())
    }

    pub fn track(&self, track_id: TrackId) -> Result<Option<Track>> {
        let sql = format!(
            "SELECT {} FROM tracks t WHERE t.id = ?1",
            track_columns("t.")
        );
        Ok(self
            .conn
            .query_row(&sql, params![track_id], row_to_track)
            .optional()?)
    }

    /// Every track, in id order.
    pub fn tracks(&self) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {} FROM tracks t WHERE {PRESENT_IN_HOME}",
            track_columns("t.")
        );
        self.query_tracks(&sql, [])
    }

    /// Tracks that belong to `label`, fully or partly: a fit of 3 or more, or
    /// a suggestion nobody has rated yet.
    pub fn tracks_with_label(&self, label: &str) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             INNER JOIN track_labels l ON t.id = l.track_id
             WHERE l.label = ?1 AND {PRESENT_IN_HOME}
               AND (l.fit >= 3 OR (l.fit IS NULL AND l.provenance = 'suggested'))",
            track_columns("t.")
        );
        self.query_tracks(&sql, [label])
    }

    /// How many suggested labels nobody has rated yet.
    pub fn unanswered_suggestions(&self) -> Result<usize> {
        let sql = format!(
            "SELECT COUNT(*) FROM track_labels l
             INNER JOIN tracks t ON t.id = l.track_id
             WHERE {PRESENT_IN_HOME} AND l.fit IS NULL AND l.provenance = 'suggested'"
        );
        let count: i64 = self.conn.query_row(&sql, [], |row| row.get(0))?;
        Ok(count as usize)
    }

    /// Tracks nobody has judged for any label, most recently added first.
    pub fn unrated_tracks(&self) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             WHERE {PRESENT_IN_HOME} AND NOT EXISTS (
                 SELECT 1 FROM track_labels l WHERE l.track_id = t.id AND l.fit IS NOT NULL
             )
             ORDER BY t.id DESC",
            track_columns("t.")
        );
        self.query_tracks(&sql, [])
    }

    /// Tracks nobody has judged for `label`: the candidates for rating it
    /// next. A judgment either way removes a track, while an unrated
    /// suggestion does not, since a suggestion is not an answer.
    pub fn tracks_without_fit(&self, label: &str) -> Result<Vec<AudioSource>> {
        let sql = format!(
            "SELECT {AUDIO_SOURCE_COLUMNS}
             FROM tracks t
             WHERE {PRESENT_IN_HOME} AND t.id NOT IN (
                 SELECT track_id FROM track_labels WHERE label = ?1 AND fit IS NOT NULL
             )"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([label], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every track's audio source: the tracks eligible for classification,
    /// and the full work list when derived data is recomputed from scratch.
    pub fn audio_sources(&self) -> Result<Vec<AudioSource>> {
        let sql = format!("SELECT {AUDIO_SOURCE_COLUMNS} FROM tracks t WHERE {PRESENT_IN_HOME}");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    // ── Labels ──────────────────────────────────────────────────────────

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

    /// Which song each track is a recording of, so copies can be recognised.
    pub fn song_keys(&self) -> Result<HashMap<TrackId, SongKey>> {
        Ok(self
            .tracks()?
            .iter()
            .map(|track| (track.id(), SongKey::of(track)))
            .collect())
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

        let sources: HashMap<TrackId, AudioSource> = self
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

    fn query_tracks<P: rusqlite::Params>(&self, sql: &str, params: P) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params, row_to_track)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Render the track column list, optionally prefixed with a table alias.
fn track_columns(prefix: &str) -> String {
    TRACK_COLUMNS
        .iter()
        .map(|c| format!("{prefix}{c}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn row_to_track(row: &rusqlite::Row) -> rusqlite::Result<Track> {
    Ok(Track {
        source: AudioSource {
            id: row.get(0)?,
            path: row.get(1)?,
            duration_secs: row.get(17)?,
        },
        tags: TrackTags {
            title: row.get(2)?,
            artist: row.get(3)?,
            album: row.get(4)?,
            album_artist: row.get(5)?,
            composer: row.get(6)?,
            genre: row.get(7)?,
            year: row.get(8)?,
            track_number: row.get(9)?,
            disc_number: row.get(10)?,
            bpm: row.get(11)?,
            key: row.get(12)?,
            rating: row.get(13)?,
            custom_tags: row.get(14)?,
            color_label: row.get(15)?,
            play_count: row.get(16)?,
        },
        file_hash: row.get(18)?,
    })
}

/// Read an [`AudioSource`] from the first three columns of a row selected
/// with [`AUDIO_SOURCE_COLUMNS`].
pub(crate) fn row_to_audio_source(row: &rusqlite::Row) -> rusqlite::Result<AudioSource> {
    Ok(AudioSource {
        id: row.get(0)?,
        path: row.get(1)?,
        duration_secs: row.get(2)?,
    })
}

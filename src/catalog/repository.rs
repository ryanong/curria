//! Persistence for the catalog's tables: `tracks`, `track_labels` and
//! `label_events`.
//!
//! Every label write goes through here, named for what it means: a label is
//! seeded, the user assigns or rates one, the model suggests one. Each fit
//! written is also appended to the label history. Other contexts never write
//! label rows themselves.

use anyhow::{Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{BTreeMap, HashMap};

use crate::catalog::import::TrackMetadata;
use crate::catalog::labels::{EventSource, Example, Fit, Label, LabelExamples, Provenance};
use crate::catalog::track::{AudioSource, Track, TrackId, TrackTags};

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
                meta.custom_tags.as_ref().map(|t| serde_json::to_string(t).unwrap_or_default()),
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
            .query_row("SELECT id FROM tracks WHERE path = ?1", params![path], |row| row.get(0))
            .optional()?)
    }

    /// Record the hash of a track's file, as measured when it was ingested.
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
        let sql = format!("SELECT {} FROM tracks t WHERE t.id = ?1", track_columns("t."));
        Ok(self
            .conn
            .query_row(&sql, params![track_id], row_to_track)
            .optional()?)
    }

    /// Every track, in id order.
    pub fn tracks(&self) -> Result<Vec<Track>> {
        let sql = format!("SELECT {} FROM tracks t", track_columns("t."));
        self.query_tracks(&sql, [])
    }

    /// Tracks that belong to `label`: a positive fit, or a suggestion nobody
    /// has rated yet.
    pub fn tracks_with_label(&self, label: &str) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             INNER JOIN track_labels l ON t.id = l.track_id
             WHERE l.label = ?1
               AND (l.fit >= 4 OR (l.fit IS NULL AND l.provenance = 'suggested'))",
            track_columns("t.")
        );
        self.query_tracks(&sql, [label])
    }

    /// Tracks nobody has judged for `label`: the candidates for rating it
    /// next. A judgment either way removes a track, while an unrated
    /// suggestion does not, since a suggestion is not an answer.
    pub fn tracks_without_fit(&self, label: &str) -> Result<Vec<AudioSource>> {
        let sql = format!(
            "SELECT {AUDIO_SOURCE_COLUMNS}
             FROM tracks t
             WHERE t.id NOT IN (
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
        let sql = format!("SELECT {AUDIO_SOURCE_COLUMNS} FROM tracks t");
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

    /// Seed `label` on a track when the label is first generated: an
    /// `original` row at the seed fit. A pair that already has a row keeps it
    /// untouched, so re-importing a labels file never undoes a judgment.
    /// Returns whether a row was created.
    pub fn seed(&self, track_id: TrackId, label: &str) -> Result<bool> {
        self.within_savepoint(|| {
            let inserted = self.insert_label(track_id, label, Provenance::Original, Some(Fit::SEED))?;
            if inserted {
                self.record_event(track_id, label, Fit::SEED, EventSource::Seed)?;
            }
            Ok(inserted)
        })
    }

    /// The user adds `label` to a track. A pair that already has a row (a
    /// suggestion, say) keeps its provenance and takes the fit.
    pub fn assign(&self, track_id: TrackId, label: &str, fit: Fit) -> Result<()> {
        self.within_savepoint(|| {
            if !self.insert_label(track_id, label, Provenance::Assigned, Some(fit))? {
                self.set_fit(track_id, label, fit)?;
            }
            self.record_event(track_id, label, fit, EventSource::User)
        })
    }

    /// The user rates an existing label. Always recorded, even when the fit is
    /// unchanged: confirming a fit is a review.
    pub fn rate(&self, track_id: TrackId, label: &str, fit: Fit) -> Result<()> {
        self.within_savepoint(|| {
            if !self.set_fit(track_id, label, fit)? {
                bail!("Track {track_id} has no '{label}' label to rate");
            }
            self.record_event(track_id, label, fit, EventSource::User)
        })
    }

    /// The model suggests `label` for a track. Declined when the pair already
    /// has a row: whatever is there was put there first, and a rated row is
    /// already the answer. Returns whether the suggestion was stored.
    pub fn suggest(&self, track_id: TrackId, label: &str) -> Result<bool> {
        self.insert_label(track_id, label, Provenance::Suggested, None)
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

    /// The training set: every track with a positive or negative fit, with
    /// its examples. Fits are read as they stood at `as_of` when given (a
    /// normalized time, see [`Self::normalize_time`]), otherwise as they are
    /// now. Borderline and unrated pairs never train.
    pub fn training_set(&self, as_of: Option<&str>) -> Result<Vec<(AudioSource, LabelExamples)>> {
        let fits = match as_of {
            Some(at) => self.fits_as_of(at)?,
            None => self.current_fits()?,
        };

        let mut by_track: BTreeMap<TrackId, LabelExamples> = BTreeMap::new();
        for (track_id, label, fit) in fits {
            let examples = by_track.entry(track_id).or_default();
            match fit.role() {
                Some(Example::Positive) => examples.positives.push(label),
                Some(Example::Negative) => examples.negatives.push(label),
                None => {}
            }
        }
        by_track.retain(|_, examples| !examples.is_empty());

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

    /// Normalize a user-supplied time (`2026-03-01`, `2026-03-01 12:00`) to
    /// the form events are stored in, rejecting one SQLite cannot read.
    pub fn normalize_time(&self, at: &str) -> Result<String> {
        let normalized: Option<String> =
            self.conn.query_row("SELECT datetime(?1)", [at], |row| row.get(0))?;
        normalized.ok_or_else(|| anyhow!("Not a date or time: '{at}'"))
    }

    /// The current time, in the form events are stored in.
    pub fn now(&self) -> Result<String> {
        Ok(self.conn.query_row("SELECT datetime('now')", [], |row| row.get(0))?)
    }

    fn current_fits(&self) -> Result<Vec<(TrackId, String, Fit)>> {
        self.query_fits("SELECT track_id, label, fit FROM track_labels WHERE fit IS NOT NULL", [])
    }

    /// Each pair's fit as of its latest event at or before `at`.
    fn fits_as_of(&self, at: &str) -> Result<Vec<(TrackId, String, Fit)>> {
        self.query_fits(
            "SELECT e.track_id, e.label, e.fit
             FROM label_events e
             WHERE e.id = (
                 SELECT e2.id FROM label_events e2
                 WHERE e2.track_id = e.track_id AND e2.label = e.label AND e2.at <= ?1
                 ORDER BY e2.at DESC, e2.id DESC LIMIT 1
             )",
            [at],
        )
    }

    fn query_fits<P: rusqlite::Params>(&self, sql: &str, params: P) -> Result<Vec<(TrackId, String, Fit)>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params, |row| {
            let fit: i64 = row.get(2)?;
            Ok((row.get(0)?, row.get(1)?, Fit::from_column(Some(fit)).expect("fit present")))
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
        Ok(inserted > 0)
    }

    fn set_fit(&self, track_id: TrackId, label: &str, fit: Fit) -> Result<bool> {
        let updated = self.conn.execute(
            "UPDATE track_labels SET fit = ?3 WHERE track_id = ?1 AND label = ?2",
            params![track_id, label, fit.value()],
        )?;
        Ok(updated > 0)
    }

    fn record_event(&self, track_id: TrackId, label: &str, fit: Fit, source: EventSource) -> Result<()> {
        self.conn.execute(
            "INSERT INTO label_events (track_id, label, fit, source) VALUES (?1, ?2, ?3, ?4)",
            params![track_id, label, fit.value(), source.as_str()],
        )?;
        Ok(())
    }

    /// Run `write` atomically. A savepoint rather than a transaction, so it
    /// nests inside a caller's transaction as well as standing alone.
    fn within_savepoint<T>(&self, write: impl FnOnce() -> Result<T>) -> Result<T> {
        self.conn.execute_batch("SAVEPOINT label_write")?;
        match write() {
            Ok(value) => {
                self.conn.execute_batch("RELEASE label_write")?;
                Ok(value)
            }
            Err(error) => {
                self.conn.execute_batch("ROLLBACK TO label_write; RELEASE label_write")?;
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

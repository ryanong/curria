//! Persistence for the catalog's tables: `tracks` and `labels`.
//!
//! Every label write goes through here, named for what it means: the user
//! assigns a label, the model proposes one, predictions are cleared. Other
//! contexts never write label rows themselves.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::import::TrackMetadata;
use crate::catalog::labels::{self, Label};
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

    /// Tracks carrying `label` from any source.
    pub fn tracks_with_label(&self, label: &str) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT DISTINCT {}
             FROM tracks t
             INNER JOIN labels l ON t.id = l.track_id
             WHERE l.label = ?1",
            track_columns("t.")
        );
        self.query_tracks(&sql, [label])
    }

    /// Tracks that do not carry `label` manually: the candidates for labeling
    /// it next. Other manual labels and any predictions are irrelevant, since
    /// a track may carry several labels and a prediction is not an answer.
    pub fn tracks_without_manual_label(&self, label: &str) -> Result<Vec<AudioSource>> {
        let sql = format!(
            "SELECT {AUDIO_SOURCE_COLUMNS}
             FROM tracks t
             WHERE t.id NOT IN (
                 SELECT track_id FROM labels WHERE source = 'manual' AND label = ?1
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

    pub fn labels_for(&self, track_id: TrackId) -> Result<Vec<Label>> {
        let mut stmt = self.conn.prepare(
            "SELECT label, source, confidence, provisional FROM labels WHERE track_id = ?1",
        )?;
        let rows = stmt.query_map(params![track_id], |row| {
            let source: String = row.get(1)?;
            Ok(Label {
                name: row.get(0)?,
                source: labels::from_columns(&source, row.get(2)?, row.get(3)?),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The user assigns `label` to a track.
    pub fn assign_manual(&self, track_id: TrackId, label: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO labels (track_id, label, source, confidence)
             VALUES (?1, ?2, 'manual', 1.0)
             ON CONFLICT(track_id, label, source) DO UPDATE SET
                confidence = excluded.confidence,
                created_at = datetime('now')",
            params![track_id, label],
        )?;
        Ok(())
    }

    /// The model proposes `label` for a track.
    ///
    /// Declined when the track already carries `label`, manually or as a
    /// prediction: a label the user assigned is already the answer, and an
    /// existing prediction is kept rather than overwritten. Returns whether
    /// the prediction was stored.
    ///
    /// `provisional` records whether the proposing model had proved itself
    /// ready for the label.
    pub fn propose_prediction(
        &self,
        track_id: TrackId,
        label: &str,
        confidence: f64,
        provisional: bool,
    ) -> Result<bool> {
        let inserted = self.conn.execute(
            "INSERT INTO labels (track_id, label, source, confidence, provisional)
             SELECT ?1, ?2, 'predicted', ?3, ?4
             WHERE NOT EXISTS (SELECT 1 FROM labels WHERE track_id = ?1 AND label = ?2)",
            params![track_id, label, confidence, provisional],
        )?;
        Ok(inserted > 0)
    }

    /// Remove every prediction on a track, leaving its manual labels.
    pub fn clear_predictions(&self, track_id: TrackId) -> Result<()> {
        self.conn.execute(
            "DELETE FROM labels WHERE track_id = ?1 AND source = 'predicted'",
            params![track_id],
        )?;
        Ok(())
    }

    /// The manually labeled training set: every track with at least one manual
    /// label, with those labels. Predictions are guesses and never train.
    pub fn manual_training_set(&self) -> Result<Vec<(AudioSource, Vec<String>)>> {
        let sources = {
            let sql = format!(
                "SELECT DISTINCT {AUDIO_SOURCE_COLUMNS}
                 FROM tracks t
                 INNER JOIN labels l ON t.id = l.track_id
                 WHERE l.source = 'manual'"
            );
            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt.query_map([], row_to_audio_source)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };

        let mut set = Vec::with_capacity(sources.len());
        for source in sources {
            let manual: Vec<String> = self
                .labels_for(source.id)?
                .into_iter()
                .filter(Label::is_manual)
                .map(|l| l.name)
                .collect();
            set.push((source, manual));
        }
        Ok(set)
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

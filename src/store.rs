use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use std::path::{Path, PathBuf};

use crate::import::TrackMetadata;

/// Default database path.
const DEFAULT_DB_DIR: &str = ".curria";
const DEFAULT_DB_NAME: &str = "library.db";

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

/// Render the track column list, optionally prefixed with a table alias.
fn track_columns(prefix: &str) -> String {
    TRACK_COLUMNS
        .iter()
        .map(|c| format!("{prefix}{c}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A track record as stored in the database.
///
/// Every field other than `id`, `path`, `duration_secs` and `file_hash` is
/// tag-derived: it exists for display and filtering only and must never reach
/// the classifier.
#[derive(Debug, Clone)]
pub struct TrackRecord {
    pub id: i64,
    pub path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub composer: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_number: Option<i32>,
    pub disc_number: Option<i32>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub rating: Option<i32>,
    pub custom_tags: Option<String>,
    pub color_label: Option<String>,
    pub play_count: Option<i32>,
    pub duration_secs: Option<f64>,
    pub file_hash: Option<String>,
}

/// A label record as stored in the database.
#[derive(Debug, Clone)]
pub struct LabelRecord {
    pub track_id: i64,
    pub label: String,
    pub source: String,
    pub confidence: f64,
}

/// One chunk embedding belonging to a track.
#[derive(Debug, Clone)]
pub struct ChunkEmbedding {
    pub chunk_index: usize,
    pub offset_secs: f64,
    pub embedding: Vec<f32>,
}

/// A chunk embedding together with the track it belongs to.
#[derive(Debug, Clone)]
pub struct TrackChunkEmbedding {
    pub track_id: i64,
    pub chunk_index: usize,
    pub offset_secs: f64,
    pub embedding: Vec<f32>,
}

/// Derived track-level embedding summary.
#[derive(Debug, Clone)]
pub struct TrackEmbeddingInfo {
    pub track_id: i64,
    pub homogeneity: Option<f32>,
    pub chunk_count: usize,
    pub analyzer_version: i64,
}

/// A stored model and the analyzer version its embeddings were computed under.
#[derive(Debug, Clone)]
pub struct ModelRecord {
    pub label_map: serde_json::Value,
    pub weights: Vec<u8>,
    /// `None` for models saved before analyzer versions were tracked.
    pub analyzer_version: Option<i64>,
}

/// The SQLite-backed store for all application state.
pub struct Store {
    conn: Connection,
}

impl Store {
    /// Open (or create) the database at the given path.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create database directory: {}", parent.display()))?;
        }

        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open database: {}", path.display()))?;

        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;

        let store = Self { conn };
        store.run_migrations()?;
        Ok(store)
    }

    /// Open the database at the default location (~/.curria/library.db).
    pub fn open_default() -> Result<Self> {
        Self::open(&default_db_path()?)
    }

    fn run_migrations(&self) -> Result<()> {
        self.conn
            .execute_batch(
                "
            CREATE TABLE IF NOT EXISTS tracks (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                path        TEXT NOT NULL UNIQUE,
                title       TEXT,
                artist      TEXT,
                album       TEXT,
                genre       TEXT,
                bpm         REAL,
                key         TEXT,
                rating      INTEGER,
                custom_tags TEXT,  -- JSON
                color_label TEXT,
                play_count  INTEGER,
                duration_secs REAL,
                file_hash   TEXT,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS labels (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                source      TEXT NOT NULL CHECK(source IN ('manual', 'predicted')),
                confidence  REAL NOT NULL DEFAULT 1.0,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(track_id, label, source)
            );

            CREATE TABLE IF NOT EXISTS models (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                label_map   TEXT NOT NULL,  -- JSON
                weights     BLOB NOT NULL,
                trained_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
            )
            .context("Failed to run database migrations")?;

        // Extended tag fields. Tag-derived, display/filtering only.
        for (column, decl) in [
            ("album_artist", "TEXT"),
            ("composer", "TEXT"),
            ("year", "INTEGER"),
            ("track_number", "INTEGER"),
            ("disc_number", "INTEGER"),
        ] {
            self.add_column_if_missing("tracks", column, decl)?;
        }

        // Models record the analyzer version they were trained under.
        self.add_column_if_missing("models", "analyzer_version", "INTEGER")?;

        // Legacy `embeddings` held one mean vector per track. A mean vector
        // cannot be decomposed back into chunks, so old rows are dropped
        // rather than migrated.
        if self.table_exists("embeddings")? && !self.column_exists("embeddings", "chunk_index")? {
            eprintln!(
                "Migrating embedding storage to per-chunk rows.\n  \
                 Existing embeddings cannot be converted (a mean vector cannot be decomposed \
                 into chunks) and are being cleared.\n  \
                 Tracks, labels and models are preserved. Run `curria ingest` to recompute \
                 embeddings."
            );
            self.conn
                .execute_batch("DROP TABLE embeddings;")
                .context("Failed to drop legacy embeddings table")?;
        }

        self.conn
            .execute_batch(
                "
            CREATE TABLE IF NOT EXISTS embeddings (
                track_id         INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                chunk_index      INTEGER NOT NULL,
                offset_secs      REAL NOT NULL,
                embedding        BLOB NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, chunk_index)
            );

            CREATE TABLE IF NOT EXISTS track_embeddings (
                track_id         INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                mean_embedding   BLOB NOT NULL,
                homogeneity      REAL,
                chunk_count      INTEGER NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
            )
            .context("Failed to create per-chunk embedding tables")?;

        Ok(())
    }

    fn table_exists(&self, table: &str) -> Result<bool> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                params![table],
                |row| row.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }

    fn column_exists(&self, table: &str, column: &str) -> Result<bool> {
        let mut stmt = self
            .conn
            .prepare(&format!("PRAGMA table_info({table})"))?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(1)?;
            if name == column {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn add_column_if_missing(&self, table: &str, column: &str, decl: &str) -> Result<()> {
        if !self.column_exists(table, column)? {
            self.conn
                .execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl};"))
                .with_context(|| format!("Failed to add {table}.{column}"))?;
        }
        Ok(())
    }

    // ── Upsert methods ──────────────────────────────────────────────────

    /// Insert or update a track from imported metadata.
    ///
    /// Absent values are left absent: `COALESCE` keeps whatever is already
    /// stored, and nothing is imputed for a missing tag.
    pub fn upsert_track(&self, meta: &TrackMetadata) -> Result<i64> {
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

    /// Replace a track's chunk embeddings with the given set.
    ///
    /// Existing rows are deleted first, so re-running ingest after an
    /// interruption can never leave duplicate or stale chunk rows behind.
    // Kept for tests and the rechunk experiment; ingest writes through
    // `write_track_embedding` instead.
    #[allow(dead_code)]
    pub fn replace_chunk_embeddings(
        &self,
        track_id: i64,
        chunks: &[ChunkEmbedding],
        analyzer_version: i64,
    ) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM embeddings WHERE track_id = ?1", params![track_id])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO embeddings (track_id, chunk_index, offset_secs, embedding, analyzer_version)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for chunk in chunks {
                stmt.execute(params![
                    track_id,
                    chunk.chunk_index as i64,
                    chunk.offset_secs,
                    embedding_to_blob(&chunk.embedding),
                    analyzer_version,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Persist one track's embedding state as a single unit.
    ///
    /// This is the ingest write path: the file hash, the per-chunk rows and
    /// the derived track-level row commit in one transaction, so an ingest
    /// interrupted mid-track can never leave chunk rows without their
    /// track-level row (or vice versa). The skip-existing logic keys on the
    /// track-level row, so a partial write would be mistaken for a complete
    /// one. Serially the window was narrow; with concurrent workers it is N
    /// times likelier, which is why the two statements are folded together
    /// rather than left as `replace_chunk_embeddings` + `upsert_track_embedding`.
    ///
    /// The two public methods above remain for callers that write one side at
    /// a time (tests, the rechunk experiment); ingest itself goes through here.
    pub fn write_track_embedding(
        &self,
        track_id: i64,
        file_hash: &str,
        chunks: &[ChunkEmbedding],
        mean_embedding: &[f32],
        homogeneity: Option<f32>,
        chunk_count: usize,
        analyzer_version: i64,
    ) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;

        tx.execute(
            "UPDATE tracks SET file_hash = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![file_hash, track_id],
        )?;

        tx.execute("DELETE FROM embeddings WHERE track_id = ?1", params![track_id])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO embeddings (track_id, chunk_index, offset_secs, embedding, analyzer_version)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for chunk in chunks {
                stmt.execute(params![
                    track_id,
                    chunk.chunk_index as i64,
                    chunk.offset_secs,
                    embedding_to_blob(&chunk.embedding),
                    analyzer_version,
                ])?;
            }
        }

        tx.execute(
            "INSERT INTO track_embeddings (track_id, mean_embedding, homogeneity, chunk_count, analyzer_version)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(track_id) DO UPDATE SET
                mean_embedding   = excluded.mean_embedding,
                homogeneity      = excluded.homogeneity,
                chunk_count      = excluded.chunk_count,
                analyzer_version = excluded.analyzer_version,
                created_at       = datetime('now')",
            params![
                track_id,
                embedding_to_blob(mean_embedding),
                homogeneity,
                chunk_count as i64,
                analyzer_version,
            ],
        )?;

        tx.commit()?;
        Ok(())
    }

    /// Store the derived track-level mean embedding and homogeneity score.
    ///
    /// `homogeneity` is `None` (stored as `NULL`) when the track has fewer
    /// than two chunks, where mean pairwise similarity is undefined.
    // Kept for tests and the rechunk experiment; ingest writes through
    // `write_track_embedding` instead.
    #[allow(dead_code)]
    pub fn upsert_track_embedding(
        &self,
        track_id: i64,
        mean_embedding: &[f32],
        homogeneity: Option<f32>,
        chunk_count: usize,
        analyzer_version: i64,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO track_embeddings (track_id, mean_embedding, homogeneity, chunk_count, analyzer_version)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(track_id) DO UPDATE SET
                mean_embedding   = excluded.mean_embedding,
                homogeneity      = excluded.homogeneity,
                chunk_count      = excluded.chunk_count,
                analyzer_version = excluded.analyzer_version,
                created_at       = datetime('now')",
            params![
                track_id,
                embedding_to_blob(mean_embedding),
                homogeneity,
                chunk_count as i64,
                analyzer_version,
            ],
        )?;
        Ok(())
    }

    /// Store a label for a track.
    pub fn upsert_label(
        &self,
        track_id: i64,
        label: &str,
        source: &str,
        confidence: f64,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO labels (track_id, label, source, confidence)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(track_id, label, source) DO UPDATE SET
                confidence = excluded.confidence,
                created_at = datetime('now')",
            params![track_id, label, source, confidence],
        )?;
        Ok(())
    }

    /// Save a trained model, recording the analyzer version it was trained on.
    pub fn save_model(
        &self,
        label_map: &serde_json::Value,
        weights: &[u8],
        analyzer_version: i64,
    ) -> Result<i64> {
        let label_map_str = serde_json::to_string(label_map)?;
        self.conn.execute(
            "INSERT INTO models (label_map, weights, analyzer_version) VALUES (?1, ?2, ?3)",
            params![label_map_str, weights, analyzer_version],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    // ── Query methods ───────────────────────────────────────────────────

    /// Tracks needing embedding work: either no stored embedding at all, or an
    /// embedding computed under an older analyzer version.
    pub fn get_tracks_needing_embeddings(&self, analyzer_version: i64) -> Result<Vec<TrackRecord>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             LEFT JOIN track_embeddings e ON t.id = e.track_id
             WHERE e.track_id IS NULL OR e.analyzer_version < ?1",
            track_columns("t.")
        );
        let mut stmt = self.conn.prepare(&sql)?;
        self.query_tracks(&mut stmt, params![analyzer_version])
    }

    /// Tracks with embeddings stored under an older analyzer version.
    pub fn get_tracks_with_stale_embeddings(
        &self,
        analyzer_version: i64,
    ) -> Result<Vec<TrackRecord>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             INNER JOIN track_embeddings e ON t.id = e.track_id
             WHERE e.analyzer_version < ?1",
            track_columns("t.")
        );
        let mut stmt = self.conn.prepare(&sql)?;
        self.query_tracks(&mut stmt, params![analyzer_version])
    }

    /// Get all tracks that have manual labels.
    pub fn get_labeled_tracks(&self) -> Result<Vec<(TrackRecord, Vec<LabelRecord>)>> {
        let tracks = {
            let sql = format!(
                "SELECT DISTINCT {}
                 FROM tracks t
                 INNER JOIN labels l ON t.id = l.track_id
                 WHERE l.source = 'manual'",
                track_columns("t.")
            );
            let mut stmt = self.conn.prepare(&sql)?;
            self.query_tracks(&mut stmt, [])?
        };

        let mut result = Vec::new();
        for track in tracks {
            let labels = self.get_labels_for_track(track.id)?;
            result.push((track, labels));
        }
        Ok(result)
    }

    /// Get all tracks that do not have predicted labels.
    pub fn get_unlabeled_tracks(&self) -> Result<Vec<TrackRecord>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             WHERE t.id NOT IN (SELECT track_id FROM labels WHERE source = 'predicted')",
            track_columns("t.")
        );
        let mut stmt = self.conn.prepare(&sql)?;
        self.query_tracks(&mut stmt, [])
    }

    /// Load track-level mean embeddings for every track that has one.
    ///
    /// Mean-pool search and the classifier read this path, so they never touch
    /// the (much larger) per-chunk rows.
    pub fn load_all_embeddings(&self) -> Result<Vec<(i64, Vec<f32>)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, mean_embedding FROM track_embeddings")?;
        let rows = stmt.query_map([], |row| {
            let track_id: i64 = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((track_id, blob))
        })?;

        let mut result = Vec::new();
        for row in rows {
            let (track_id, blob) = row?;
            result.push((track_id, blob_to_embedding(&blob)));
        }
        Ok(result)
    }

    /// Load every per-chunk embedding in the library (section-level search).
    pub fn load_all_chunk_embeddings(&self) -> Result<Vec<TrackChunkEmbedding>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id, chunk_index, offset_secs, embedding
             FROM embeddings ORDER BY track_id, chunk_index",
        )?;
        let rows = stmt.query_map([], |row| {
            let chunk_index: i64 = row.get(1)?;
            let blob: Vec<u8> = row.get(3)?;
            Ok(TrackChunkEmbedding {
                track_id: row.get(0)?,
                chunk_index: chunk_index as usize,
                offset_secs: row.get(2)?,
                embedding: blob_to_embedding(&blob),
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    /// Chunk embeddings for a single track, ordered by chunk index.
    pub fn get_chunk_embeddings(&self, track_id: i64) -> Result<Vec<ChunkEmbedding>> {
        let mut stmt = self.conn.prepare(
            "SELECT chunk_index, offset_secs, embedding
             FROM embeddings WHERE track_id = ?1 ORDER BY chunk_index",
        )?;
        let rows = stmt.query_map(params![track_id], |row| {
            let chunk_index: i64 = row.get(0)?;
            let blob: Vec<u8> = row.get(2)?;
            Ok(ChunkEmbedding {
                chunk_index: chunk_index as usize,
                offset_secs: row.get(1)?,
                embedding: blob_to_embedding(&blob),
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    /// Derived track-level embedding summary for one track.
    pub fn get_track_embedding_info(&self, track_id: i64) -> Result<Option<TrackEmbeddingInfo>> {
        let info = self
            .conn
            .query_row(
                "SELECT track_id, homogeneity, chunk_count, analyzer_version
                 FROM track_embeddings WHERE track_id = ?1",
                params![track_id],
                |row| {
                    let chunk_count: i64 = row.get(2)?;
                    Ok(TrackEmbeddingInfo {
                        track_id: row.get(0)?,
                        homogeneity: row.get(1)?,
                        chunk_count: chunk_count as usize,
                        analyzer_version: row.get(3)?,
                    })
                },
            )
            .optional()?;
        Ok(info)
    }

    /// Get the most recently trained model.
    pub fn get_latest_model(&self) -> Result<Option<ModelRecord>> {
        let row = self
            .conn
            .query_row(
                "SELECT label_map, weights, analyzer_version
                 FROM models ORDER BY trained_at DESC, id DESC LIMIT 1",
                [],
                |row| {
                    let label_map_str: String = row.get(0)?;
                    let weights: Vec<u8> = row.get(1)?;
                    let analyzer_version: Option<i64> = row.get(2)?;
                    Ok((label_map_str, weights, analyzer_version))
                },
            )
            .optional()?;

        match row {
            Some((label_map_str, weights, analyzer_version)) => Ok(Some(ModelRecord {
                label_map: serde_json::from_str(&label_map_str)?,
                weights,
                analyzer_version,
            })),
            None => Ok(None),
        }
    }

    /// Get a track by its ID.
    pub fn get_track(&self, id: i64) -> Result<Option<TrackRecord>> {
        let sql = format!("SELECT {} FROM tracks t WHERE t.id = ?1", track_columns("t."));
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt.query(params![id])?;
        if let Some(row) = rows.next()? {
            Ok(Some(row_to_track(row)?))
        } else {
            Ok(None)
        }
    }

    /// Get all tracks, optionally filtered by label.
    pub fn get_all_tracks(&self, label_filter: Option<&str>) -> Result<Vec<TrackRecord>> {
        if let Some(label) = label_filter {
            let sql = format!(
                "SELECT DISTINCT {}
                 FROM tracks t
                 INNER JOIN labels l ON t.id = l.track_id
                 WHERE l.label = ?1",
                track_columns("t.")
            );
            let mut stmt = self.conn.prepare(&sql)?;
            self.query_tracks(&mut stmt, [label])
        } else {
            let sql = format!("SELECT {} FROM tracks t", track_columns("t."));
            let mut stmt = self.conn.prepare(&sql)?;
            self.query_tracks(&mut stmt, [])
        }
    }

    /// Get labels for a specific track.
    pub fn get_labels_for_track(&self, track_id: i64) -> Result<Vec<LabelRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id, label, source, confidence FROM labels WHERE track_id = ?1",
        )?;
        let rows = stmt.query_map(params![track_id], |row| {
            Ok(LabelRecord {
                track_id: row.get(0)?,
                label: row.get(1)?,
                source: row.get(2)?,
                confidence: row.get(3)?,
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    /// Get the derived track-level mean embedding for a specific track.
    pub fn get_embedding(&self, track_id: i64) -> Result<Option<Vec<f32>>> {
        let blob: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT mean_embedding FROM track_embeddings WHERE track_id = ?1",
                params![track_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(blob.map(|b| blob_to_embedding(&b)))
    }

    /// Update the file hash for a track.
    // Kept for tests; ingest folds this into `write_track_embedding`.
    #[allow(dead_code)]
    pub fn update_file_hash(&self, track_id: i64, hash: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET file_hash = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![hash, track_id],
        )?;
        Ok(())
    }

    /// Delete predicted labels for a track.
    pub fn delete_predicted_labels(&self, track_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM labels WHERE track_id = ?1 AND source = 'predicted'",
            params![track_id],
        )?;
        Ok(())
    }

    /// Remove a track from the database (but NOT from disk).
    pub fn remove_track(&self, track_id: i64) -> Result<()> {
        self.conn.execute(
            "DELETE FROM tracks WHERE id = ?1",
            params![track_id],
        )?;
        Ok(())
    }

    /// Get all tracks (for dedup purposes, includes file_hash).
    pub fn get_all_tracks_for_dedup(&self) -> Result<Vec<TrackRecord>> {
        self.get_all_tracks(None)
    }

    fn query_tracks<P: rusqlite::Params>(
        &self,
        stmt: &mut rusqlite::Statement,
        params: P,
    ) -> Result<Vec<TrackRecord>> {
        let rows = stmt.query_map(params, |row| row_to_track(row))?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }
}

fn row_to_track(row: &rusqlite::Row) -> rusqlite::Result<TrackRecord> {
    Ok(TrackRecord {
        id: row.get(0)?,
        path: row.get(1)?,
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
        duration_secs: row.get(17)?,
        file_hash: row.get(18)?,
    })
}

/// Get the default database path.
pub fn default_db_path() -> Result<PathBuf> {
    let home = std::env::var("HOME").context("HOME environment variable not set")?;
    Ok(PathBuf::from(home).join(DEFAULT_DB_DIR).join(DEFAULT_DB_NAME))
}

/// Convert f32 embedding slice to bytes for SQLite BLOB storage.
fn embedding_to_blob(embedding: &[f32]) -> Vec<u8> {
    embedding
        .iter()
        .flat_map(|f| f.to_le_bytes())
        .collect()
}

/// Convert SQLite BLOB bytes back to f32 embedding vector.
fn blob_to_embedding(blob: &[u8]) -> Vec<f32> {
    blob.chunks_exact(4)
        .map(|chunk| f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
        .collect()
}

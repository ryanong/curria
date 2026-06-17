use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use std::path::{Path, PathBuf};

use crate::import::TrackMetadata;

/// Default database path.
const DEFAULT_DB_DIR: &str = ".curria";
const DEFAULT_DB_NAME: &str = "library.db";

/// A track record as stored in the database.
#[derive(Debug, Clone)]
pub struct TrackRecord {
    pub id: i64,
    pub path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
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
        self.conn.execute_batch(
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

            CREATE TABLE IF NOT EXISTS embeddings (
                track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                embedding   BLOB NOT NULL,
                chunk_count INTEGER NOT NULL,
                created_at  TEXT NOT NULL DEFAULT (datetime('now'))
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
        Ok(())
    }

    // ── Upsert methods ──────────────────────────────────────────────────

    /// Insert or update a track from imported metadata.
    pub fn upsert_track(&self, meta: &TrackMetadata) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO tracks (path, title, artist, album, genre, bpm, key, rating, custom_tags, color_label, play_count, duration_secs)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(path) DO UPDATE SET
                title       = COALESCE(excluded.title, tracks.title),
                artist      = COALESCE(excluded.artist, tracks.artist),
                album       = COALESCE(excluded.album, tracks.album),
                genre       = COALESCE(excluded.genre, tracks.genre),
                bpm         = COALESCE(excluded.bpm, tracks.bpm),
                key         = COALESCE(excluded.key, tracks.key),
                rating      = COALESCE(excluded.rating, tracks.rating),
                custom_tags = COALESCE(excluded.custom_tags, tracks.custom_tags),
                color_label = COALESCE(excluded.color_label, tracks.color_label),
                play_count  = COALESCE(excluded.play_count, tracks.play_count),
                duration_secs = COALESCE(excluded.duration_secs, tracks.duration_secs),
                updated_at  = datetime('now')",
            params![
                meta.path,
                meta.title,
                meta.artist,
                meta.album,
                meta.genre,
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

    /// Store an embedding for a track.
    pub fn upsert_embedding(&self, track_id: i64, embedding: &[f32], chunk_count: usize) -> Result<()> {
        let blob = embedding_to_blob(embedding);
        self.conn.execute(
            "INSERT INTO embeddings (track_id, embedding, chunk_count)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET
                embedding   = excluded.embedding,
                chunk_count = excluded.chunk_count,
                created_at  = datetime('now')",
            params![track_id, blob, chunk_count as i32],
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

    /// Save a trained model to the database.
    pub fn save_model(&self, label_map: &serde_json::Value, weights: &[u8]) -> Result<i64> {
        let label_map_str = serde_json::to_string(label_map)?;
        self.conn.execute(
            "INSERT INTO models (label_map, weights) VALUES (?1, ?2)",
            params![label_map_str, weights],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    // ── Query methods ───────────────────────────────────────────────────

    /// Get all tracks that do not yet have embeddings.
    pub fn get_tracks_without_embeddings(&self) -> Result<Vec<TrackRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.path, t.title, t.artist, t.album, t.genre, t.bpm, t.key,
                    t.rating, t.custom_tags, t.color_label, t.play_count, t.duration_secs, t.file_hash
             FROM tracks t
             LEFT JOIN embeddings e ON t.id = e.track_id
             WHERE e.track_id IS NULL",
        )?;
        self.query_tracks(&mut stmt, [])
    }

    /// Get all tracks that have manual labels.
    pub fn get_labeled_tracks(&self) -> Result<Vec<(TrackRecord, Vec<LabelRecord>)>> {
        let tracks = {
            let mut stmt = self.conn.prepare(
                "SELECT DISTINCT t.id, t.path, t.title, t.artist, t.album, t.genre, t.bpm, t.key,
                        t.rating, t.custom_tags, t.color_label, t.play_count, t.duration_secs, t.file_hash
                 FROM tracks t
                 INNER JOIN labels l ON t.id = l.track_id
                 WHERE l.source = 'manual'",
            )?;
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
        let mut stmt = self.conn.prepare(
            "SELECT t.id, t.path, t.title, t.artist, t.album, t.genre, t.bpm, t.key,
                    t.rating, t.custom_tags, t.color_label, t.play_count, t.duration_secs, t.file_hash
             FROM tracks t
             WHERE t.id NOT IN (SELECT track_id FROM labels WHERE source = 'predicted')",
        )?;
        self.query_tracks(&mut stmt, [])
    }

    /// Load all embeddings from the database into memory.
    pub fn load_all_embeddings(&self) -> Result<Vec<(i64, Vec<f32>)>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id, embedding FROM embeddings",
        )?;
        let rows = stmt.query_map([], |row| {
            let track_id: i64 = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((track_id, blob))
        })?;

        let mut result = Vec::new();
        for row in rows {
            let (track_id, blob) = row?;
            let embedding = blob_to_embedding(&blob);
            result.push((track_id, embedding));
        }
        Ok(result)
    }

    /// Get the most recently trained model.
    pub fn get_latest_model(&self) -> Result<Option<(serde_json::Value, Vec<u8>)>> {
        let mut stmt = self.conn.prepare(
            "SELECT label_map, weights FROM models ORDER BY trained_at DESC LIMIT 1",
        )?;
        let mut rows = stmt.query([])?;

        if let Some(row) = rows.next()? {
            let label_map_str: String = row.get(0)?;
            let weights: Vec<u8> = row.get(1)?;
            let label_map: serde_json::Value = serde_json::from_str(&label_map_str)?;
            Ok(Some((label_map, weights)))
        } else {
            Ok(None)
        }
    }

    /// Get a track by its ID.
    pub fn get_track(&self, id: i64) -> Result<Option<TrackRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, path, title, artist, album, genre, bpm, key,
                    rating, custom_tags, color_label, play_count, duration_secs, file_hash
             FROM tracks WHERE id = ?1",
        )?;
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
            let mut stmt = self.conn.prepare(
                "SELECT DISTINCT t.id, t.path, t.title, t.artist, t.album, t.genre, t.bpm, t.key,
                        t.rating, t.custom_tags, t.color_label, t.play_count, t.duration_secs, t.file_hash
                 FROM tracks t
                 INNER JOIN labels l ON t.id = l.track_id
                 WHERE l.label = ?1",
            )?;
            self.query_tracks(&mut stmt, [label])
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT id, path, title, artist, album, genre, bpm, key,
                        rating, custom_tags, color_label, play_count, duration_secs, file_hash
                 FROM tracks",
            )?;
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

    /// Get the embedding for a specific track.
    pub fn get_embedding(&self, track_id: i64) -> Result<Option<Vec<f32>>> {
        let mut stmt = self.conn.prepare(
            "SELECT embedding FROM embeddings WHERE track_id = ?1",
        )?;
        let mut rows = stmt.query(params![track_id])?;
        if let Some(row) = rows.next()? {
            let blob: Vec<u8> = row.get(0)?;
            Ok(Some(blob_to_embedding(&blob)))
        } else {
            Ok(None)
        }
    }

    /// Update the file hash for a track.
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
        let mut stmt = self.conn.prepare(
            "SELECT id, path, title, artist, album, genre, bpm, key,
                    rating, custom_tags, color_label, play_count, duration_secs, file_hash
             FROM tracks",
        )?;
        self.query_tracks(&mut stmt, [])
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
        genre: row.get(5)?,
        bpm: row.get(6)?,
        key: row.get(7)?,
        rating: row.get(8)?,
        custom_tags: row.get(9)?,
        color_label: row.get(10)?,
        play_count: row.get(11)?,
        duration_secs: row.get(12)?,
        file_hash: row.get(13)?,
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

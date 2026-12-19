use anyhow::{Context, Result};
use rusqlite::Connection;

pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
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
    Ok(())
}

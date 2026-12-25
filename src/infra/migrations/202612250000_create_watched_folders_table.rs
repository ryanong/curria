use anyhow::{Context, Result};
use rusqlite::Connection;

/// Folders whose audio files are read alongside the home library.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS watched_folders (
                id       INTEGER PRIMARY KEY,
                path     TEXT NOT NULL UNIQUE,
                added_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the watched folders table")
}

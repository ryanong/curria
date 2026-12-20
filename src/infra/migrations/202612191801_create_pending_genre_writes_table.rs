use anyhow::{Context, Result};
use rusqlite::Connection;

/// Songs whose file genre must be brought in step with their tags, with why
/// the last try failed, if it did.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS pending_genre_writes (
                track_id  INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                problem   TEXT,
                queued_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the pending genre writes table")
}

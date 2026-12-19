use anyhow::{Context, Result};
use rusqlite::Connection;

/// Changes the user asked for, kept until they approve or discard them.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS waiting_changes (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                change         TEXT NOT NULL,  -- JSON: HomeChange
                problem        TEXT,           -- why it could not be written, if tried
                partly_written INTEGER NOT NULL DEFAULT 0,
                queued_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the waiting changes table")
}

use anyhow::{Context, Result};
use rusqlite::Connection;

/// MuQ's track vectors. A separate table from `track_embeddings` because the
/// two encoders have their own versions and either vector can exist alone.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS muq_track_embeddings (
                track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                embedding    BLOB NOT NULL,
                window_count INTEGER NOT NULL,
                muq_version  INTEGER NOT NULL,
                created_at   TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the MuQ embedding table")?;
    Ok(())
}

use anyhow::{Context, Result};
use rusqlite::Connection;

/// Intensity over each track's length. A separate table from `audio_features`
/// because it has its own version: an old or missing curve must not make the
/// classifier's inputs look stale.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS intensity_curves (
                track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                version    INTEGER NOT NULL,
                curve      TEXT NOT NULL,  -- JSON: the parts in order, each 0 to 100
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the intensity curve table")?;
    Ok(())
}

use anyhow::{Context, Result};
use rusqlite::Connection;

/// The tempo the user set for a song. It wins over the file's BPM and the
/// measured one, and no update writes here.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS chosen_tempos (
                track_id  INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                bpm       INTEGER NOT NULL CHECK (bpm BETWEEN 30 AND 300),
                chosen_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the chosen tempos table")?;
    Ok(())
}

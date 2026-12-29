use anyhow::{Context, Result};
use rusqlite::Connection;

/// Which shown tracks have been compared with missing ones, and the pairs
/// whose fingerprints matched but that did not sound alike.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS match_checked (
                track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS unclear_matches (
                hidden_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                new_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (hidden_id, new_id)
            );
            ",
    )
    .context("Failed to create the song matching tables")?;
    Ok(())
}

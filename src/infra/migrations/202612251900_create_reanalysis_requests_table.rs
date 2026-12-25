use anyhow::{Context, Result};
use rusqlite::Connection;

/// When the user last asked for every song to be analyzed, or listened to,
/// again. A song whose results are older than its kind's request is redone.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS reanalysis_requests (
                kind         TEXT PRIMARY KEY CHECK (kind IN ('analysis', 'listening')),
                requested_at TEXT NOT NULL
            );
            ",
    )
    .context("Failed to create the reanalysis requests table")?;
    Ok(())
}

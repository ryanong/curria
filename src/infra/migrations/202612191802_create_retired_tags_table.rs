use anyhow::{Context, Result};
use rusqlite::Connection;

/// Tag names the user deleted or renamed away from. Write-back still removes
/// them from genres, and the model no longer suggests them.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS retired_tags (
                name       TEXT PRIMARY KEY COLLATE NOCASE,
                retired_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the retired tags table")
}

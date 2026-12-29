use anyhow::{Context, Result};
use rusqlite::Connection;

/// When the user hid a song they no longer want to use; none while it is shown.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch("ALTER TABLE tracks ADD COLUMN hidden_at TEXT;")
        .context("Failed to add when a song was hidden")?;
    Ok(())
}

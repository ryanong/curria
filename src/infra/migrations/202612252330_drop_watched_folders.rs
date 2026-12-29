use anyhow::{Context, Result};
use rusqlite::Connection;

/// Watched folders are gone. Their songs go missing at the next sync, which
/// marks missing every song the home does not hold.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch("DROP TABLE IF EXISTS watched_folders;")
        .context("Failed to drop the watched folders table")?;
    Ok(())
}

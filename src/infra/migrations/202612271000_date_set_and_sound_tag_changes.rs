use anyhow::{Context, Result};
use rusqlite::Connection;

/// Lists what was used latest. A set not changed since is as old as its
/// creation; a switch made before this has no date.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "ALTER TABLE sets ADD COLUMN updated_at TEXT;
         UPDATE sets SET updated_at = created_at;
         ALTER TABLE sound_tag_switches ADD COLUMN switched_at TEXT;",
    )
    .context("Failed to date the changes of sets and sound tags")?;
    Ok(())
}

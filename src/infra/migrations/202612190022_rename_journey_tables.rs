use super::helpers::table_exists;
use anyhow::{Context, Result};
use rusqlite::Connection;

/// Sets were once called journeys. Rename their tables and the column that
/// joins them, keeping every stored set.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    if !table_exists(conn, "journeys")? {
        return Ok(());
    }
    conn.execute_batch(
        "
            ALTER TABLE journeys RENAME TO sets;
            ALTER TABLE journey_sections RENAME TO set_sections;
            ALTER TABLE journey_songs RENAME TO set_songs;
            ALTER TABLE set_sections RENAME COLUMN journey_id TO set_id;
            ALTER TABLE set_songs RENAME COLUMN journey_id TO set_id;
            ",
    )
    .context("Failed to rename the journey tables")
}

use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

/// What the last read of the home found.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "home", "read_new", "INTEGER")?;
    add_column_if_missing(conn, "home", "read_retagged", "INTEGER")?;
    add_column_if_missing(conn, "home", "read_removed", "INTEGER")
}

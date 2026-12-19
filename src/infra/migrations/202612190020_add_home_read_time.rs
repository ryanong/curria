use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "home", "read_at", "TEXT")
}

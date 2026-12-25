use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

/// How many songs joined each teaching playlist at the last read.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(
        conn,
        "training_playlists",
        "joined_at_last_read",
        "INTEGER NOT NULL DEFAULT 0",
    )
}

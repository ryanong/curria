use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

/// Extended tag fields. Tag-derived, display/filtering only.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    for (column, decl) in [
        ("album_artist", "TEXT"),
        ("composer", "TEXT"),
        ("year", "INTEGER"),
        ("track_number", "INTEGER"),
        ("disc_number", "INTEGER"),
    ] {
        add_column_if_missing(conn, "tracks", column, decl)?;
    }
    Ok(())
}

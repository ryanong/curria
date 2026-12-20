use anyhow::{Context, Result};
use rusqlite::Connection;

/// Genre tokens the user chose not to make tags, keyed by their
/// case-folded form, with the spelling they were first seen in.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS ignored_genres (
                token_key  TEXT PRIMARY KEY,
                token      TEXT NOT NULL,
                ignored_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the ignored genres table")
}

#[cfg(test)]
mod tests {
    use super::super::helpers::table_exists;

    #[test]
    fn a_new_library_has_the_ignored_genres_table() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();

        super::super::run(&conn).unwrap();

        assert!(table_exists(&conn, "ignored_genres").unwrap());
    }
}

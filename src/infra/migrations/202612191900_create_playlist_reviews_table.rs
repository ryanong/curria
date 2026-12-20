use anyhow::{Context, Result};
use rusqlite::Connection;

/// What the user chose for each home playlist on import review. A playlist
/// absent here is still waiting for review.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS playlist_reviews (
                home_playlist_id TEXT PRIMARY KEY,
                choice           TEXT NOT NULL CHECK(choice IN ('tag', 'journey', 'ignored')),
                reviewed_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the playlist reviews table")
}

#[cfg(test)]
mod tests {
    use super::super::helpers::table_exists;

    #[test]
    fn a_new_library_has_the_playlist_reviews_table() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();

        super::super::run(&conn).unwrap();

        assert!(table_exists(&conn, "playlist_reviews").unwrap());
    }
}

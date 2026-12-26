use anyhow::{Context, Result};
use rusqlite::Connection;

/// A playlist reviewed as a set was stored as a "journey", the name sets had
/// before they were renamed. SQLite can't change a CHECK, so the table is
/// built again.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "ALTER TABLE playlist_reviews RENAME TO old_playlist_reviews;
         CREATE TABLE playlist_reviews (
                home_playlist_id TEXT PRIMARY KEY,
                choice           TEXT NOT NULL CHECK(choice IN ('tag', 'set', 'ignored')),
                reviewed_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );
         INSERT INTO playlist_reviews (home_playlist_id, choice, reviewed_at)
             SELECT home_playlist_id, CASE choice WHEN 'journey' THEN 'set' ELSE choice END, reviewed_at
             FROM old_playlist_reviews;
         DROP TABLE old_playlist_reviews;",
    )
    .context("Failed to store reviewed sets as sets")?;
    Ok(())
}

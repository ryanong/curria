use anyhow::{Context, Result};
use rusqlite::Connection;

/// Each sound tag keeps the likeness its songs need, which the vocabulary held
/// before. Sound tags saved until now are not carried over; the songs switched
/// by hand are kept.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            DELETE FROM sound_tag_members;
            DELETE FROM sound_term_embeddings;
            DROP TABLE sound_tags;
            CREATE TABLE sound_tags (
                term      TEXT PRIMARY KEY,
                threshold REAL NOT NULL,
                saved_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to give sound tags a line of their own")?;
    Ok(())
}

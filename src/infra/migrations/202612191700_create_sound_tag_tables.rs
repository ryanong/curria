use anyhow::{Context, Result};
use rusqlite::Connection;

/// Sound tags: the terms the user saved, the songs each had when its genre
/// was last written, the songs switched by hand, and cached term embeddings.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS sound_tags (
                term     TEXT PRIMARY KEY,
                saved_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS sound_tag_members (
                term     TEXT NOT NULL REFERENCES sound_tags(term) ON DELETE CASCADE,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (term, track_id)
            );
            CREATE TABLE IF NOT EXISTS sound_tag_switches (
                term     TEXT NOT NULL,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                is_on    INTEGER NOT NULL,
                PRIMARY KEY (term, track_id)
            );
            CREATE TABLE IF NOT EXISTS sound_term_embeddings (
                term      TEXT PRIMARY KEY,
                version   INTEGER NOT NULL,
                embedding BLOB NOT NULL
            );
            ",
    )
    .context("Failed to create the sound tag tables")
}

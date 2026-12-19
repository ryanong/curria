use anyhow::{Context, Result};
use rusqlite::Connection;

/// Sets the user builds in curria. A song's place is its section's position
/// and its own position within it.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS sets (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                name       TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS set_sections (
                set_id   INTEGER NOT NULL REFERENCES sets(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                name     TEXT NOT NULL,
                PRIMARY KEY (set_id, position)
            );
            CREATE TABLE IF NOT EXISTS set_songs (
                set_id   INTEGER NOT NULL REFERENCES sets(id) ON DELETE CASCADE,
                section  INTEGER NOT NULL,
                position INTEGER NOT NULL,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (set_id, section, position),
                UNIQUE (set_id, track_id)
            );
            ",
    )
    .context("Failed to create the set tables")
}

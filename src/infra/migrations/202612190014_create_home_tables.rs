use anyhow::{Context, Result};
use rusqlite::Connection;

pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS home (
                id        INTEGER PRIMARY KEY CHECK(id = 1),
                kind      TEXT NOT NULL,
                location  TEXT NOT NULL,  -- JSON, shaped by kind
                chosen_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS training_playlists (
                label            TEXT PRIMARY KEY,
                home_playlist_id TEXT NOT NULL UNIQUE,
                orphaned         INTEGER NOT NULL DEFAULT 0,
                linked_at        TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS playlist_members (
                home_playlist_id TEXT NOT NULL,
                home_track_id    TEXT NOT NULL,
                PRIMARY KEY (home_playlist_id, home_track_id)
            );
            ",
    )
    .context("Failed to create home tables")
}

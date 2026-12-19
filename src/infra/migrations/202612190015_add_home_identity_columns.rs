use super::helpers::add_column_if_missing;
use anyhow::{Context, Result};
use rusqlite::Connection;

pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "tracks", "home_track_id", "TEXT")?;
    add_column_if_missing(
        conn,
        "tracks",
        "present_in_home",
        "INTEGER NOT NULL DEFAULT 1",
    )?;
    conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_tracks_home_track_id ON tracks(home_track_id);",
    )
    .context("Failed to index tracks.home_track_id")
}

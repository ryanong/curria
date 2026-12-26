use anyhow::{Context, Result};
use rusqlite::Connection;

/// Each song's audio fingerprint, which tells the same recording apart from
/// other songs whatever file it is in.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS fingerprints (
                track_id         INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                -- Chromaprint items, little-endian u32s.
                fingerprint      BLOB NOT NULL,
                analyzer_version INTEGER NOT NULL
            );
            ",
    )
    .context("Failed to create the fingerprints table")?;
    Ok(())
}

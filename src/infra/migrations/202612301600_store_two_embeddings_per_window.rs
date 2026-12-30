use anyhow::{Context, Result};
use rusqlite::Connection;

/// Curria listens with one model that gives two embeddings per window. The
/// vectors of the models before it cannot be compared with its own, so the
/// tables start empty and every song is listened to again.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            DROP TABLE muq_track_embeddings;
            DROP TABLE embeddings;
            DROP TABLE track_embeddings;
            CREATE TABLE embeddings (
                track_id         INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                chunk_index      INTEGER NOT NULL,
                offset_secs      REAL NOT NULL,
                embedding        BLOB NOT NULL,
                tagging          BLOB NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, chunk_index)
            );
            CREATE TABLE track_embeddings (
                track_id         INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                mean_embedding   BLOB NOT NULL,
                tagging          BLOB NOT NULL,
                homogeneity      REAL,
                chunk_count      INTEGER NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now'))
            );
            DELETE FROM sound_term_embeddings;
            DELETE FROM sound_tag_members;
            ",
    )
    .context("Failed to make room for the listening model's embeddings")?;
    Ok(())
}

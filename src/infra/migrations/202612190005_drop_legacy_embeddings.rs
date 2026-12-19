use super::helpers::{column_exists, table_exists};
use anyhow::{Context, Result};
use rusqlite::Connection;

/// Legacy `embeddings` held one mean vector per track. A mean vector cannot be
/// decomposed back into chunks, so old rows are dropped rather than migrated.
pub fn run(conn: &Connection, notices: &mut Vec<String>) -> Result<()> {
    if table_exists(conn, "embeddings")? && !column_exists(conn, "embeddings", "chunk_index")? {
        notices.push(
            "Migrating embedding storage to per-chunk rows.\n  \
             Existing embeddings cannot be converted (a mean vector cannot be decomposed \
             into chunks) and are being cleared.\n  \
             Tracks, labels and models are preserved. Run `curria ingest` to recompute \
             embeddings."
                .to_string(),
        );
        conn.execute_batch("DROP TABLE embeddings;")
            .context("Failed to drop legacy embeddings table")?;
    }
    Ok(())
}

use anyhow::{Context, Result};
use rusqlite::Connection;

/// The reserved audit subset: a deterministic, uniformly random slice of the
/// labeled pool that guided selection must never offer. Persisted so it stays
/// stable across runs, and so a validation pass can report accuracy on it
/// separately from overall held-out accuracy — the only way label narrowing
/// under guided selection is detectable rather than assumed away.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS audit_subset (
                track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                reserved_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create audit subset table")?;
    Ok(())
}

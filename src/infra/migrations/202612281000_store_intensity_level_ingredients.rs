use anyhow::{Context, Result};
use rusqlite::Connection;

/// Keeps what a song's intensity level is worked out from beside its curve.
/// Curves measured before this have none, and are measured again.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "ALTER TABLE intensity_curves ADD COLUMN percussive REAL;
         ALTER TABLE intensity_curves ADD COLUMN onsets REAL;
         ALTER TABLE intensity_curves ADD COLUMN crest_factor REAL;",
    )
    .context("Failed to add the intensity level's ingredients")?;
    Ok(())
}

use anyhow::{Context, Result};
use rusqlite::Connection;

/// Tempo values other analysers committed to, kept only to score ours against.
/// Validation data, never a classifier input and never a fallback for a track
/// we failed to analyse.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS tempo_reference (
                track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                -- `TBPM` and friends, as imported into `tracks.bpm`. Written as
                -- a rounded integer in this library, so an agreement tolerance
                -- against it must allow at least ±0.5 BPM before any estimator
                -- error is counted.
                tag_bpm      REAL,
                -- Traktor's beatgrid tempo, a full f32 and therefore the
                -- stronger reference of the two.
                traktor_bpm  REAL,
                updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create reference tempo table")?;
    Ok(())
}

use anyhow::{Context, Result};
use rusqlite::Connection;

/// Per-label readiness verdicts, keyed by the model they were measured for.
/// The verdict JSON is the authoritative record; `label` and `ready` are
/// duplicated as columns so a caller can key on them without parsing every
/// row. The learning-curve evidence travels with its verdict so the "why not
/// ready" story survives a retrain.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS label_readiness (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                model_id    INTEGER NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                ready       INTEGER NOT NULL,
                verdict     TEXT NOT NULL,  -- JSON: ReadinessVerdict
                curve       TEXT NOT NULL,  -- JSON: LearningCurve
                measured_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(model_id, label)
            );
            ",
    )
    .context("Failed to create label readiness table")?;
    Ok(())
}

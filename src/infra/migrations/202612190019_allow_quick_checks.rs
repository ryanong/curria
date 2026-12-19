use super::helpers::{add_column_if_missing, column_is_required};
use anyhow::{Context, Result};
use rusqlite::Connection;

/// A model from a background update is marked quick, so the next update can
/// replace it, and its verdicts have no learning curve. SQLite cannot drop a
/// NOT NULL constraint, so the verdicts table is rebuilt, keeping every row.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "models", "quick", "INTEGER NOT NULL DEFAULT 0")?;
    if !column_is_required(conn, "label_readiness", "curve")? {
        return Ok(());
    }
    conn.execute_batch(
            "
            CREATE TABLE label_readiness_rebuilt (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                model_id    INTEGER NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                ready       INTEGER NOT NULL,
                verdict     TEXT NOT NULL,  -- JSON: ReadinessVerdict
                curve       TEXT,           -- JSON: LearningCurve, when measured
                measured_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(model_id, label)
            );
            INSERT INTO label_readiness_rebuilt (id, model_id, label, ready, verdict, curve, measured_at)
                SELECT id, model_id, label, ready, verdict, NULLIF(curve, 'null'), measured_at
                FROM label_readiness;
            DROP TABLE label_readiness;
            ALTER TABLE label_readiness_rebuilt RENAME TO label_readiness;
            ",
        )
        .context("Failed to rebuild label_readiness for optional curves")
}

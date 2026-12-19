use super::helpers::add_column_if_missing;
use anyhow::{Context, Result};
use rusqlite::Connection;

/// Every score a model gave a (track, label) pair, whether or not it cleared
/// the threshold, so "this model scored it low" is distinguishable from "this
/// model never scored it" and scores stay comparable across models.
/// `trained_as_of` is the label snapshot a model's training set was read at.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS label_scores (
                track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                model_id    INTEGER NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                score       REAL NOT NULL,
                provisional INTEGER NOT NULL DEFAULT 0,
                scored_at   TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, label, model_id)
            );
            ",
    )
    .context("Failed to create label score table")?;
    add_column_if_missing(conn, "models", "trained_as_of", "TEXT")
}

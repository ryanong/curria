use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

/// Predicted labels carry the readiness gate's provenance marker: provisional
/// predictions are recorded as such rather than presented as a ready model's
/// verdict.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "labels", "provisional", "INTEGER NOT NULL DEFAULT 0")
}

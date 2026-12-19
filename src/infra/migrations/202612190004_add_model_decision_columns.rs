use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

/// Models store their calibrated per-label thresholds and the feature layout
/// their weights assume, so classification applies the trained decision rule
/// and rejects a layout drift rather than misreading it.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "models", "thresholds", "TEXT")?;
    add_column_if_missing(conn, "models", "feature_layout", "TEXT")
}

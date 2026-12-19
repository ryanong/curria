use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

/// Models record the analyzer version they were trained under, and the
/// feature transform their weights assume.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "models", "analyzer_version", "INTEGER")?;
    add_column_if_missing(conn, "models", "feature_stats", "TEXT")
}

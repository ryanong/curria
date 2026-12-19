use super::helpers::add_column_if_missing;
use anyhow::Result;
use rusqlite::Connection;

/// Columns added after the table first shipped. Nullable, because an existing
/// row was written before the feature was measured and there is no value that
/// would be true of it — the `analyzer_version` bump is what causes those rows
/// to be recomputed and filled in.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    for (column, decl) in [("decay_time", "REAL"), ("timbre_jitter", "REAL")] {
        add_column_if_missing(conn, "audio_features", column, decl)?;
    }
    Ok(())
}

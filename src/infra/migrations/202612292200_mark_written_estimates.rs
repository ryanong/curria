use anyhow::{Context, Result};
use rusqlite::Connection;

/// Whether a BPM curria wrote was an estimate. Until now only sure ones were
/// written.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "ALTER TABLE written_bpms ADD COLUMN is_estimate INTEGER NOT NULL DEFAULT 0;",
    )
    .context("Failed to add whether a written BPM was an estimate")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bpm_written_before_was_not_an_estimate() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE written_bpms (track_id INTEGER PRIMARY KEY, bpm REAL NOT NULL);
             INSERT INTO written_bpms VALUES (1, 84.0);",
        )
        .unwrap();

        run(&conn, &mut vec![]).unwrap();

        let is_estimate: bool = conn
            .query_row("SELECT is_estimate FROM written_bpms", [], |row| row.get(0))
            .unwrap();
        assert!(!is_estimate);
    }
}

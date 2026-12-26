use anyhow::{Context, Result};
use rusqlite::Connection;

/// The tempo chosen for each song from its analysis and the songs that sound
/// like it, how sure it is, the check that says whether sure tempos can be
/// written, and the BPMs curria has written to the home.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS measured_tempo (
                track_id INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                -- NULL when the grade is 'none'.
                bpm      REAL,
                grade    TEXT NOT NULL CHECK (grade IN ('sure', 'estimate', 'none')),
                version  INTEGER NOT NULL
            );

            -- One row: the last leave-one-out check of sure tempos against
            -- file BPMs.
            CREATE TABLE IF NOT EXISTS tempo_check (
                id         INTEGER PRIMARY KEY CHECK (id = 1),
                songs      INTEGER NOT NULL,
                agreeing   INTEGER NOT NULL,
                version    INTEGER NOT NULL,
                checked_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            -- A BPM read back from a song listed here is curria's own, not
            -- the file's.
            CREATE TABLE IF NOT EXISTS written_bpms (
                track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                bpm        REAL NOT NULL,
                written_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the measured tempo tables")?;
    Ok(())
}

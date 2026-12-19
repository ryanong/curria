use anyhow::{Context, Result};
use rusqlite::Connection;

/// SQLite cannot alter a CHECK constraint, so the log is rebuilt with a
/// nullable fit (a withdrawal) and the `sync` source, keeping every event.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    if label_events_allow_sync(conn)? {
        return Ok(());
    }
    conn.execute_batch(
        "
            CREATE TABLE label_events_rebuilt (
                id       INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label    TEXT NOT NULL,
                fit      INTEGER CHECK(fit BETWEEN 1 AND 5),
                source   TEXT NOT NULL CHECK(source IN ('seed', 'user', 'migration', 'sync')),
                at       TEXT NOT NULL DEFAULT (datetime('now'))
            );
            INSERT INTO label_events_rebuilt (id, track_id, label, fit, source, at)
                SELECT id, track_id, label, fit, source, at FROM label_events;
            DROP TABLE label_events;
            ALTER TABLE label_events_rebuilt RENAME TO label_events;
            CREATE INDEX IF NOT EXISTS idx_label_events_pair
                ON label_events(track_id, label, at);
            ",
    )
    .context("Failed to rebuild label_events for sync events")
}

fn label_events_allow_sync(conn: &Connection) -> Result<bool> {
    let sql: String = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'label_events'",
        [],
        |row| row.get(0),
    )?;
    Ok(sql.contains("'sync'"))
}

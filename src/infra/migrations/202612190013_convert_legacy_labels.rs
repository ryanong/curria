use super::helpers::table_exists;
use anyhow::{Context, Result};
use rusqlite::Connection;

/// One row per (track, label) with a provenance and a 1–5 fit, and an
/// append-only log of every fit set.
///
/// The first step still creates the legacy `labels` table on every open, so
/// this step drains whatever it holds and drops it each time; on a converted
/// database that is an empty table and costs nothing.
pub fn run(conn: &Connection, notices: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS track_labels (
                track_id   INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label      TEXT NOT NULL,
                provenance TEXT NOT NULL CHECK(provenance IN ('original', 'suggested', 'assigned')),
                fit        INTEGER CHECK(fit BETWEEN 1 AND 5),
                created_at TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, label)
            );

            CREATE TABLE IF NOT EXISTS label_events (
                id       INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label    TEXT NOT NULL,
                fit      INTEGER NOT NULL CHECK(fit BETWEEN 1 AND 5),
                source   TEXT NOT NULL CHECK(source IN ('seed', 'user', 'migration')),
                at       TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_label_events_pair
                ON label_events(track_id, label, at);
            ",
    )
    .context("Failed to create graded label tables")?;

    if !table_exists(conn, "labels")? {
        return Ok(());
    }
    let legacy: i64 = conn.query_row("SELECT COUNT(*) FROM labels", [], |row| row.get(0))?;
    if legacy > 0 {
        migrate_legacy_label_rows(conn)?;
        notices.push(format!(
            "Converted {legacy} labels to graded fits.\n  \
             Manual labels are now seeded labels at fit 4; predictions are unrated \
             suggestions with their confidence kept as a score."
        ));
    }
    conn.execute_batch("DROP TABLE labels;")
        .context("Failed to drop legacy labels table")?;
    Ok(())
}

/// Manual labels become `original` rows at fit 4, dated at their creation.
/// Predictions become unrated `suggested` rows where no manual label covers
/// the pair, and their confidence becomes a score under the latest model.
fn migrate_legacy_label_rows(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "
            INSERT OR IGNORE INTO track_labels (track_id, label, provenance, fit, created_at)
            SELECT track_id, label, 'original', 4, created_at
            FROM labels WHERE source = 'manual';

            INSERT INTO label_events (track_id, label, fit, source, at)
            SELECT track_id, label, 4, 'migration', created_at
            FROM labels WHERE source = 'manual';

            INSERT OR IGNORE INTO track_labels (track_id, label, provenance, fit, created_at)
            SELECT track_id, label, 'suggested', NULL, created_at
            FROM labels WHERE source = 'predicted';

            INSERT OR IGNORE INTO label_scores (track_id, label, model_id, score, provisional, scored_at)
            SELECT l.track_id, l.label, m.id, l.confidence, l.provisional, l.created_at
            FROM labels l, (SELECT MAX(id) AS id FROM models) m
            WHERE l.source = 'predicted' AND m.id IS NOT NULL;
            ",
    )
    .context("Failed to convert legacy labels")
}

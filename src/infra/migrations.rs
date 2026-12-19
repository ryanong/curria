//! The schema, as one ordered list of idempotent steps.
//!
//! Every step is safe to re-run (`CREATE TABLE IF NOT EXISTS`, add a column
//! only if it is missing), so opening an existing database applies exactly the
//! steps it has not seen. Steps run in foreign-key order — `tracks` first —
//! and each names the context that owns the tables it touches. New steps are
//! appended; existing ones are never edited, since a database in the field may
//! already have run them.

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

/// The context that owns a step's tables.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Catalog,
    Sets,
    Embedding,
    Features,
    Modeling,
    Lab,
}

/// One idempotent schema step.
pub struct Step {
    pub owner: Owner,
    pub description: &'static str,
    run: fn(&Connection, &mut Vec<String>) -> Result<()>,
}

/// Every step, in the order it runs.
pub const STEPS: &[Step] = &[
    Step {
        owner: Owner::Catalog,
        description: "tracks, labels and models tables",
        run: create_core_tables,
    },
    Step {
        owner: Owner::Catalog,
        description: "extended tag columns on tracks",
        run: add_extended_tag_columns,
    },
    Step {
        owner: Owner::Modeling,
        description: "analyzer version and feature statistics on models",
        run: add_model_provenance_columns,
    },
    Step {
        owner: Owner::Catalog,
        description: "provisional marker on labels",
        run: add_provisional_label_column,
    },
    Step {
        owner: Owner::Modeling,
        description: "thresholds and feature layout on models",
        run: add_model_decision_columns,
    },
    Step {
        owner: Owner::Embedding,
        description: "drop the legacy one-vector-per-track embeddings table",
        run: drop_legacy_embeddings,
    },
    Step {
        owner: Owner::Embedding,
        description: "per-chunk and track-level embedding tables",
        run: create_embedding_tables,
    },
    Step {
        owner: Owner::Features,
        description: "computed audio features table",
        run: create_audio_features_table,
    },
    Step {
        owner: Owner::Lab,
        description: "reference tempo table",
        run: create_tempo_reference_table,
    },
    Step {
        owner: Owner::Features,
        description: "stillness columns on audio features",
        run: add_stillness_columns,
    },
    Step {
        owner: Owner::Modeling,
        description: "per-label readiness verdicts table",
        run: create_label_readiness_table,
    },
    Step {
        owner: Owner::Lab,
        description: "reserved audit subset table",
        run: create_audit_subset_table,
    },
    Step {
        owner: Owner::Modeling,
        description: "per-model label scores and training snapshot time",
        run: create_label_score_table,
    },
    Step {
        owner: Owner::Catalog,
        description: "graded track labels and their event log, from legacy labels",
        run: convert_legacy_labels,
    },
    Step {
        owner: Owner::Catalog,
        description: "home library, training playlists and their last-synced members",
        run: create_home_tables,
    },
    Step {
        owner: Owner::Catalog,
        description: "home identity and presence on tracks",
        run: add_home_identity_columns,
    },
    Step {
        owner: Owner::Catalog,
        description: "sync events and fit withdrawals in the label log",
        run: allow_sync_label_events,
    },
    Step {
        owner: Owner::Embedding,
        description: "track-level MuQ embedding table",
        run: create_muq_embedding_table,
    },
    Step {
        owner: Owner::Features,
        description: "intensity curve table",
        run: create_intensity_curve_table,
    },
    Step {
        owner: Owner::Modeling,
        description: "quick models, and readiness verdicts without a learning curve",
        run: allow_quick_checks,
    },
    Step {
        owner: Owner::Catalog,
        description: "when the home was last read",
        run: add_home_read_time,
    },
    Step {
        owner: Owner::Catalog,
        description: "changes to the home waiting for approval",
        run: create_waiting_changes_table,
    },
    Step {
        owner: Owner::Sets,
        description: "sets stored under their old name, journeys",
        run: rename_journey_tables,
    },
    Step {
        owner: Owner::Sets,
        description: "sets, their sections and their songs",
        run: create_set_tables,
    },
];

/// Run every step. Returns any notices a step produced for the user.
pub fn run(conn: &Connection) -> Result<Vec<String>> {
    let mut notices = Vec::new();
    for step in STEPS {
        (step.run)(conn, &mut notices).with_context(|| {
            format!("Migration failed ({:?}): {}", step.owner, step.description)
        })?;
    }
    Ok(notices)
}

fn create_core_tables(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS tracks (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                path        TEXT NOT NULL UNIQUE,
                title       TEXT,
                artist      TEXT,
                album       TEXT,
                genre       TEXT,
                bpm         REAL,
                key         TEXT,
                rating      INTEGER,
                custom_tags TEXT,  -- JSON
                color_label TEXT,
                play_count  INTEGER,
                duration_secs REAL,
                file_hash   TEXT,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS labels (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                source      TEXT NOT NULL CHECK(source IN ('manual', 'predicted')),
                confidence  REAL NOT NULL DEFAULT 1.0,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(track_id, label, source)
            );

            CREATE TABLE IF NOT EXISTS models (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                label_map   TEXT NOT NULL,  -- JSON
                weights     BLOB NOT NULL,
                trained_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to run database migrations")?;
    Ok(())
}

/// Extended tag fields. Tag-derived, display/filtering only.
fn add_extended_tag_columns(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    for (column, decl) in [
        ("album_artist", "TEXT"),
        ("composer", "TEXT"),
        ("year", "INTEGER"),
        ("track_number", "INTEGER"),
        ("disc_number", "INTEGER"),
    ] {
        add_column_if_missing(conn, "tracks", column, decl)?;
    }
    Ok(())
}

/// Models record the analyzer version they were trained under, and the
/// feature transform their weights assume.
fn add_model_provenance_columns(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "models", "analyzer_version", "INTEGER")?;
    add_column_if_missing(conn, "models", "feature_stats", "TEXT")
}

/// Predicted labels carry the readiness gate's provenance marker: provisional
/// predictions are recorded as such rather than presented as a ready model's
/// verdict.
fn add_provisional_label_column(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "labels", "provisional", "INTEGER NOT NULL DEFAULT 0")
}

/// Models store their calibrated per-label thresholds and the feature layout
/// their weights assume, so classification applies the trained decision rule
/// and rejects a layout drift rather than misreading it.
fn add_model_decision_columns(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "models", "thresholds", "TEXT")?;
    add_column_if_missing(conn, "models", "feature_layout", "TEXT")
}

/// Legacy `embeddings` held one mean vector per track. A mean vector cannot be
/// decomposed back into chunks, so old rows are dropped rather than migrated.
fn drop_legacy_embeddings(conn: &Connection, notices: &mut Vec<String>) -> Result<()> {
    if table_exists(conn, "embeddings")? && !column_exists(conn, "embeddings", "chunk_index")? {
        notices.push(
            "Migrating embedding storage to per-chunk rows.\n  \
             Existing embeddings cannot be converted (a mean vector cannot be decomposed \
             into chunks) and are being cleared.\n  \
             Tracks, labels and models are preserved. Run `curria ingest` to recompute \
             embeddings."
                .to_string(),
        );
        conn.execute_batch("DROP TABLE embeddings;")
            .context("Failed to drop legacy embeddings table")?;
    }
    Ok(())
}

fn create_embedding_tables(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS embeddings (
                track_id         INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                chunk_index      INTEGER NOT NULL,
                offset_secs      REAL NOT NULL,
                embedding        BLOB NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now')),
                PRIMARY KEY (track_id, chunk_index)
            );

            CREATE TABLE IF NOT EXISTS track_embeddings (
                track_id         INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                mean_embedding   BLOB NOT NULL,
                homogeneity      REAL,
                chunk_count      INTEGER NOT NULL,
                analyzer_version INTEGER NOT NULL,
                created_at       TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create per-chunk embedding tables")?;
    Ok(())
}

/// MuQ's track vectors. A separate table from `track_embeddings` because the
/// two encoders have their own versions and either vector can exist alone.
fn create_muq_embedding_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS muq_track_embeddings (
                track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                embedding    BLOB NOT NULL,
                window_count INTEGER NOT NULL,
                muq_version  INTEGER NOT NULL,
                created_at   TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the MuQ embedding table")?;
    Ok(())
}

/// Intensity over each track's length. A separate table from `audio_features`
/// because it has its own version: an old or missing curve must not make the
/// classifier's inputs look stale.
fn create_intensity_curve_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS intensity_curves (
                track_id   INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                version    INTEGER NOT NULL,
                curve      TEXT NOT NULL,  -- JSON: the parts in order, each 0 to 100
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the intensity curve table")?;
    Ok(())
}

/// Computed features, keyed by track. A separate table from `tracks` because
/// these are derived values with a version and a recomputation story, whereas
/// `tracks` holds imported facts.
///
/// Every nullable column here means "undefined", never "zero". See
/// `crate::features::features` for why that distinction is load-bearing.
fn create_audio_features_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS audio_features (
                track_id           INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                analyzer_version   INTEGER NOT NULL,
                analyzed_secs      REAL NOT NULL,
                features           TEXT NOT NULL,  -- JSON: the full AudioFeatures record
                -- Columns duplicated out of the JSON so search can filter on
                -- them in SQL. NULL where the feature is undefined, which is
                -- what excludes a track from a filter rather than matching it
                -- against a substituted value.
                primary_bpm        REAL,
                beat_confidence    REAL NOT NULL,
                tempo_stability    REAL,
                onset_rate         REAL NOT NULL,
                hpss_ratio         REAL NOT NULL,
                attack_sharpness   REAL NOT NULL,
                decay_time         REAL,
                lufs               REAL NOT NULL,
                crest_factor       REAL NOT NULL,
                dynamic_range      REAL NOT NULL,
                key_confidence     REAL NOT NULL,
                camelot            TEXT,
                mode               TEXT,
                modulation_count   INTEGER NOT NULL,
                spectral_centroid  REAL NOT NULL,
                spectral_rolloff   REAL NOT NULL,
                spectral_flatness  REAL NOT NULL,
                spectral_bandwidth REAL NOT NULL,
                stereo_width       REAL NOT NULL,
                low_end_energy     REAL NOT NULL,
                -- Mean frame-to-frame centroid change. Nullable only because a
                -- row written by an older analyzer predates the column; every
                -- row at the current version carries a measured value.
                timbre_jitter      REAL,
                created_at         TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_audio_features_bpm
                ON audio_features(primary_bpm) WHERE primary_bpm IS NOT NULL;

            CREATE INDEX IF NOT EXISTS idx_audio_features_camelot
                ON audio_features(camelot) WHERE camelot IS NOT NULL;
            ",
    )
    .context("Failed to create computed feature tables")?;
    Ok(())
}

/// Tempo values other analysers committed to, kept only to score ours against.
/// Validation data, never a classifier input and never a fallback for a track
/// we failed to analyse.
fn create_tempo_reference_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS tempo_reference (
                track_id     INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                -- `TBPM` and friends, as imported into `tracks.bpm`. Written as
                -- a rounded integer in this library, so an agreement tolerance
                -- against it must allow at least ±0.5 BPM before any estimator
                -- error is counted.
                tag_bpm      REAL,
                -- Traktor's beatgrid tempo, a full f32 and therefore the
                -- stronger reference of the two.
                traktor_bpm  REAL,
                updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create reference tempo table")?;
    Ok(())
}

/// Columns added after the table first shipped. Nullable, because an existing
/// row was written before the feature was measured and there is no value that
/// would be true of it — the `analyzer_version` bump is what causes those rows
/// to be recomputed and filled in.
fn add_stillness_columns(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    for (column, decl) in [("decay_time", "REAL"), ("timbre_jitter", "REAL")] {
        add_column_if_missing(conn, "audio_features", column, decl)?;
    }
    Ok(())
}

/// Per-label readiness verdicts, keyed by the model they were measured for.
/// The verdict JSON is the authoritative record; `label` and `ready` are
/// duplicated as columns so a caller can key on them without parsing every
/// row. The learning-curve evidence travels with its verdict so the "why not
/// ready" story survives a retrain.
fn create_label_readiness_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS label_readiness (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                model_id    INTEGER NOT NULL REFERENCES models(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                ready       INTEGER NOT NULL,
                verdict     TEXT NOT NULL,  -- JSON: ReadinessVerdict
                curve       TEXT NOT NULL,  -- JSON: LearningCurve
                measured_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(model_id, label)
            );
            ",
    )
    .context("Failed to create label readiness table")?;
    Ok(())
}

/// The reserved audit subset: a deterministic, uniformly random slice of the
/// labeled pool that guided selection must never offer. Persisted so it stays
/// stable across runs, and so a validation pass can report accuracy on it
/// separately from overall held-out accuracy — the only way label narrowing
/// under guided selection is detectable rather than assumed away.
fn create_audit_subset_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS audit_subset (
                track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                reserved_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create audit subset table")?;
    Ok(())
}

/// Every score a model gave a (track, label) pair, whether or not it cleared
/// the threshold, so "this model scored it low" is distinguishable from "this
/// model never scored it" and scores stay comparable across models.
/// `trained_as_of` is the label snapshot a model's training set was read at.
fn create_label_score_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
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

/// One row per (track, label) with a provenance and a 1–5 fit, and an
/// append-only log of every fit set.
///
/// The first step still creates the legacy `labels` table on every open, so
/// this step drains whatever it holds and drops it each time; on a converted
/// database that is an empty table and costs nothing.
fn convert_legacy_labels(conn: &Connection, notices: &mut Vec<String>) -> Result<()> {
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

fn create_home_tables(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS home (
                id        INTEGER PRIMARY KEY CHECK(id = 1),
                kind      TEXT NOT NULL,
                location  TEXT NOT NULL,  -- JSON, shaped by kind
                chosen_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS training_playlists (
                label            TEXT PRIMARY KEY,
                home_playlist_id TEXT NOT NULL UNIQUE,
                orphaned         INTEGER NOT NULL DEFAULT 0,
                linked_at        TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS playlist_members (
                home_playlist_id TEXT NOT NULL,
                home_track_id    TEXT NOT NULL,
                PRIMARY KEY (home_playlist_id, home_track_id)
            );
            ",
    )
    .context("Failed to create home tables")
}

fn add_home_identity_columns(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "tracks", "home_track_id", "TEXT")?;
    add_column_if_missing(
        conn,
        "tracks",
        "present_in_home",
        "INTEGER NOT NULL DEFAULT 1",
    )?;
    conn.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_tracks_home_track_id ON tracks(home_track_id);",
    )
    .context("Failed to index tracks.home_track_id")
}

/// SQLite cannot alter a CHECK constraint, so the log is rebuilt with a
/// nullable fit (a withdrawal) and the `sync` source, keeping every event.
fn allow_sync_label_events(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    if label_events_allow_sync(conn)? {
        return Ok(());
    }
    let rebuild = conn.unchecked_transaction()?;
    rebuild
        .execute_batch(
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
        .context("Failed to rebuild label_events for sync events")?;
    Ok(rebuild.commit()?)
}

/// A model from a background update is marked quick, so the next update can
/// replace it, and its verdicts have no learning curve. SQLite cannot drop a
/// NOT NULL constraint, so the verdicts table is rebuilt, keeping every row.
fn allow_quick_checks(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "models", "quick", "INTEGER NOT NULL DEFAULT 0")?;
    if !column_is_required(conn, "label_readiness", "curve")? {
        return Ok(());
    }
    let rebuild = conn.unchecked_transaction()?;
    rebuild
        .execute_batch(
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
        .context("Failed to rebuild label_readiness for optional curves")?;
    Ok(rebuild.commit()?)
}

fn add_home_read_time(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    add_column_if_missing(conn, "home", "read_at", "TEXT")
}

/// Changes the user asked for, kept until they approve or discard them.
fn create_waiting_changes_table(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS waiting_changes (
                id             INTEGER PRIMARY KEY AUTOINCREMENT,
                change         TEXT NOT NULL,  -- JSON: HomeChange
                problem        TEXT,           -- why it could not be written, if tried
                partly_written INTEGER NOT NULL DEFAULT 0,
                queued_at      TEXT NOT NULL DEFAULT (datetime('now'))
            );
            ",
    )
    .context("Failed to create the waiting changes table")
}

/// Sets were once called journeys. Rename their tables and the column that
/// joins them, keeping every stored set.
fn rename_journey_tables(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    if !table_exists(conn, "journeys")? {
        return Ok(());
    }
    conn.execute_batch(
        "
            ALTER TABLE journeys RENAME TO sets;
            ALTER TABLE journey_sections RENAME TO set_sections;
            ALTER TABLE journey_songs RENAME TO set_songs;
            ALTER TABLE set_sections RENAME COLUMN journey_id TO set_id;
            ALTER TABLE set_songs RENAME COLUMN journey_id TO set_id;
            ",
    )
    .context("Failed to rename the journey tables")
}

/// Sets the user builds in curria. A song's place is its section's position
/// and its own position within it.
fn create_set_tables(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS sets (
                id         INTEGER PRIMARY KEY AUTOINCREMENT,
                name       TEXT NOT NULL,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE IF NOT EXISTS set_sections (
                set_id   INTEGER NOT NULL REFERENCES sets(id) ON DELETE CASCADE,
                position INTEGER NOT NULL,
                name     TEXT NOT NULL,
                PRIMARY KEY (set_id, position)
            );
            CREATE TABLE IF NOT EXISTS set_songs (
                set_id   INTEGER NOT NULL REFERENCES sets(id) ON DELETE CASCADE,
                section  INTEGER NOT NULL,
                position INTEGER NOT NULL,
                track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                PRIMARY KEY (set_id, section, position),
                UNIQUE (set_id, track_id)
            );
            ",
    )
    .context("Failed to create the set tables")
}

fn column_is_required(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    Ok(conn.query_row(
        "SELECT \"notnull\" FROM pragma_table_info(?1) WHERE name = ?2",
        params![table, column],
        |row| row.get(0),
    )?)
}

fn label_events_allow_sync(conn: &Connection) -> Result<bool> {
    let sql: String = conn.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'label_events'",
        [],
        |row| row.get(0),
    )?;
    Ok(sql.contains("'sync'"))
}

pub fn table_exists(conn: &Connection, table: &str) -> Result<bool> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![table],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

fn column_exists(conn: &Connection, table: &str, column: &str) -> Result<bool> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let name: String = row.get(1)?;
        if name == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn add_column_if_missing(conn: &Connection, table: &str, column: &str, decl: &str) -> Result<()> {
    if !column_exists(conn, table, column)? {
        conn.execute_batch(&format!("ALTER TABLE {table} ADD COLUMN {column} {decl};"))
            .with_context(|| format!("Failed to add {table}.{column}"))?;
    }
    Ok(())
}

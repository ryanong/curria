//! The schema, as an ordered list of migrations, each run once.
//!
//! A library records every migration it has applied in `schema_migrations`.
//! Opening it runs the ones it has not recorded, in version order, each in
//! its own transaction with its record. Migrations live one per file, named
//! `<version>_<name>.rs`, with a `YYYYMMDDHHMM` version so changes made in
//! parallel do not collide. A migration is never edited once shipped: add a
//! new one instead.

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, params};
use std::collections::BTreeSet;

pub(crate) mod helpers;

#[path = "202612190001_add_extended_tag_columns.rs"]
mod add_extended_tag_columns;
#[path = "202612190015_add_home_identity_columns.rs"]
mod add_home_identity_columns;
#[path = "202612201000_add_home_read_counts.rs"]
mod add_home_read_counts;
#[path = "202612190020_add_home_read_time.rs"]
mod add_home_read_time;
#[path = "202612190004_add_model_decision_columns.rs"]
mod add_model_decision_columns;
#[path = "202612190002_add_model_provenance_columns.rs"]
mod add_model_provenance_columns;
#[path = "202612190003_add_provisional_label_column.rs"]
mod add_provisional_label_column;
#[path = "202612190009_add_stillness_columns.rs"]
mod add_stillness_columns;
#[path = "202612250001_add_training_playlist_joined.rs"]
mod add_training_playlist_joined;
#[path = "202612190019_allow_quick_checks.rs"]
mod allow_quick_checks;
#[path = "202612190016_allow_sync_label_events.rs"]
mod allow_sync_label_events;
#[path = "202612190013_convert_legacy_labels.rs"]
mod convert_legacy_labels;
#[path = "202612190007_create_audio_features_table.rs"]
mod create_audio_features_table;
#[path = "202612190011_create_audit_subset_table.rs"]
mod create_audit_subset_table;
#[path = "202612190000_create_core_tables.rs"]
mod create_core_tables;
#[path = "202612190006_create_embedding_tables.rs"]
mod create_embedding_tables;
#[path = "202612190014_create_home_tables.rs"]
mod create_home_tables;
#[path = "202612191800_create_ignored_genres_table.rs"]
mod create_ignored_genres_table;
#[path = "202612190018_create_intensity_curve_table.rs"]
mod create_intensity_curve_table;
#[path = "202612190010_create_label_readiness_table.rs"]
mod create_label_readiness_table;
#[path = "202612190012_create_label_score_table.rs"]
mod create_label_score_table;
#[path = "202612190017_create_muq_embedding_table.rs"]
mod create_muq_embedding_table;
#[path = "202612191801_create_pending_genre_writes_table.rs"]
mod create_pending_genre_writes_table;
#[path = "202612191900_create_playlist_reviews_table.rs"]
mod create_playlist_reviews_table;
#[path = "202612191802_create_retired_tags_table.rs"]
mod create_retired_tags_table;
#[path = "202612190023_create_set_tables.rs"]
mod create_set_tables;
#[path = "202612191700_create_sound_tag_tables.rs"]
mod create_sound_tag_tables;
#[path = "202612190008_create_tempo_reference_table.rs"]
mod create_tempo_reference_table;
#[path = "202612190021_create_waiting_changes_table.rs"]
mod create_waiting_changes_table;
#[path = "202612250000_create_watched_folders_table.rs"]
mod create_watched_folders_table;
#[path = "202612190005_drop_legacy_embeddings.rs"]
mod drop_legacy_embeddings;
#[path = "202612190022_rename_journey_tables.rs"]
mod rename_journey_tables;

type Run = fn(&Connection, &mut Vec<String>) -> Result<()>;

/// One schema change. `run` returns notices for the user through its list.
pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    run: Run,
}

/// Every migration, in version order.
///
/// The baseline, up to and including `create_set_tables`, ran on every open
/// before versions were recorded, so it must stay safe to re-run: a library
/// from before then runs it once more. Migrations after it need not be.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 202612190000,
        name: "create_core_tables",
        run: create_core_tables::run,
    },
    Migration {
        version: 202612190001,
        name: "add_extended_tag_columns",
        run: add_extended_tag_columns::run,
    },
    Migration {
        version: 202612190002,
        name: "add_model_provenance_columns",
        run: add_model_provenance_columns::run,
    },
    Migration {
        version: 202612190003,
        name: "add_provisional_label_column",
        run: add_provisional_label_column::run,
    },
    Migration {
        version: 202612190004,
        name: "add_model_decision_columns",
        run: add_model_decision_columns::run,
    },
    Migration {
        version: 202612190005,
        name: "drop_legacy_embeddings",
        run: drop_legacy_embeddings::run,
    },
    Migration {
        version: 202612190006,
        name: "create_embedding_tables",
        run: create_embedding_tables::run,
    },
    Migration {
        version: 202612190007,
        name: "create_audio_features_table",
        run: create_audio_features_table::run,
    },
    Migration {
        version: 202612190008,
        name: "create_tempo_reference_table",
        run: create_tempo_reference_table::run,
    },
    Migration {
        version: 202612190009,
        name: "add_stillness_columns",
        run: add_stillness_columns::run,
    },
    Migration {
        version: 202612190010,
        name: "create_label_readiness_table",
        run: create_label_readiness_table::run,
    },
    Migration {
        version: 202612190011,
        name: "create_audit_subset_table",
        run: create_audit_subset_table::run,
    },
    Migration {
        version: 202612190012,
        name: "create_label_score_table",
        run: create_label_score_table::run,
    },
    Migration {
        version: 202612190013,
        name: "convert_legacy_labels",
        run: convert_legacy_labels::run,
    },
    Migration {
        version: 202612190014,
        name: "create_home_tables",
        run: create_home_tables::run,
    },
    Migration {
        version: 202612190015,
        name: "add_home_identity_columns",
        run: add_home_identity_columns::run,
    },
    Migration {
        version: 202612190016,
        name: "allow_sync_label_events",
        run: allow_sync_label_events::run,
    },
    Migration {
        version: 202612190017,
        name: "create_muq_embedding_table",
        run: create_muq_embedding_table::run,
    },
    Migration {
        version: 202612190018,
        name: "create_intensity_curve_table",
        run: create_intensity_curve_table::run,
    },
    Migration {
        version: 202612190019,
        name: "allow_quick_checks",
        run: allow_quick_checks::run,
    },
    Migration {
        version: 202612190020,
        name: "add_home_read_time",
        run: add_home_read_time::run,
    },
    Migration {
        version: 202612190021,
        name: "create_waiting_changes_table",
        run: create_waiting_changes_table::run,
    },
    Migration {
        version: 202612190022,
        name: "rename_journey_tables",
        run: rename_journey_tables::run,
    },
    Migration {
        version: 202612190023,
        name: "create_set_tables",
        run: create_set_tables::run,
    },
    // End of the idempotent baseline. New migrations go below.
    Migration {
        version: 202612191700,
        name: "create_sound_tag_tables",
        run: create_sound_tag_tables::run,
    },
    Migration {
        version: 202612191800,
        name: "create_ignored_genres_table",
        run: create_ignored_genres_table::run,
    },
    Migration {
        version: 202612191801,
        name: "create_pending_genre_writes_table",
        run: create_pending_genre_writes_table::run,
    },
    Migration {
        version: 202612191802,
        name: "create_retired_tags_table",
        run: create_retired_tags_table::run,
    },
    Migration {
        version: 202612191900,
        name: "create_playlist_reviews_table",
        run: create_playlist_reviews_table::run,
    },
    Migration {
        version: 202612201000,
        name: "add_home_read_counts",
        run: add_home_read_counts::run,
    },
    Migration {
        version: 202612250000,
        name: "create_watched_folders_table",
        run: create_watched_folders_table::run,
    },
    Migration {
        version: 202612250001,
        name: "add_training_playlist_joined",
        run: add_training_playlist_joined::run,
    },
];

/// Bring the schema up to date. Returns any notices a migration produced.
pub fn run(conn: &Connection) -> Result<Vec<String>> {
    run_migrations(conn, MIGRATIONS)
}

fn run_migrations(conn: &Connection, migrations: &[Migration]) -> Result<Vec<String>> {
    check_order(migrations)?;
    create_schema_migrations(conn)?;
    let applied = applied_versions(conn)?;
    refuse_unknown_versions(&applied, migrations)?;

    let mut notices = Vec::new();
    for migration in migrations {
        if !applied.contains(&migration.version) {
            apply(conn, migration, &mut notices)?;
        }
    }
    Ok(notices)
}

fn check_order(migrations: &[Migration]) -> Result<()> {
    for pair in migrations.windows(2) {
        if pair[0].version >= pair[1].version {
            bail!(
                "Migrations out of order: {} ({}) comes before {} ({})",
                pair[0].version,
                pair[0].name,
                pair[1].version,
                pair[1].name
            );
        }
    }
    Ok(())
}

fn create_schema_migrations(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version    INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL DEFAULT (datetime('now'))
        );",
    )
    .context("Failed to create schema_migrations")
}

fn applied_versions(conn: &Connection) -> Result<BTreeSet<i64>> {
    let mut stmt = conn.prepare("SELECT version FROM schema_migrations")?;
    let versions = stmt
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(versions)
}

fn refuse_unknown_versions(applied: &BTreeSet<i64>, migrations: &[Migration]) -> Result<()> {
    let known: BTreeSet<i64> = migrations.iter().map(|m| m.version).collect();
    if let Some(unknown) = applied.difference(&known).next() {
        bail!(
            "This library was written by a newer curria (it has schema migration {unknown}, \
             which this version does not know). Update curria to open it."
        );
    }
    Ok(())
}

fn apply(conn: &Connection, migration: &Migration, notices: &mut Vec<String>) -> Result<()> {
    let failed = || {
        format!(
            "Migration {} ({}) failed",
            migration.version, migration.name
        )
    };
    let transaction = conn.unchecked_transaction().with_context(failed)?;
    (migration.run)(&transaction, notices).with_context(failed)?;
    transaction
        .execute(
            "INSERT INTO schema_migrations (version) VALUES (?1)",
            params![migration.version],
        )
        .with_context(failed)?;
    transaction.commit().with_context(failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use helpers::table_exists;

    fn create_a(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
        conn.execute_batch("CREATE TABLE a (id INTEGER);")?;
        Ok(())
    }

    fn create_b(conn: &Connection, notices: &mut Vec<String>) -> Result<()> {
        conn.execute_batch("CREATE TABLE b (id INTEGER);")?;
        notices.push("made b".to_string());
        Ok(())
    }

    fn create_c_then_fail(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
        conn.execute_batch("CREATE TABLE c (id INTEGER);")?;
        bail!("boom")
    }

    const A: Migration = Migration {
        version: 1,
        name: "create_a",
        run: create_a,
    };
    const B: Migration = Migration {
        version: 2,
        name: "create_b",
        run: create_b,
    };
    const C: Migration = Migration {
        version: 3,
        name: "create_c_then_fail",
        run: create_c_then_fail,
    };

    fn recorded(conn: &Connection) -> Vec<i64> {
        applied_versions(conn).unwrap().into_iter().collect()
    }

    #[test]
    fn runs_only_pending_migrations() {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn, &[A]).unwrap();

        let notices = run_migrations(&conn, &[A, B]).unwrap();

        assert_eq!(notices, vec!["made b".to_string()]);
        assert_eq!(recorded(&conn), vec![1, 2]);
    }

    #[test]
    fn skips_recorded_migrations() {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn, &[A, B]).unwrap();

        let notices = run_migrations(&conn, &[A, B]).unwrap();

        assert!(notices.is_empty());
    }

    #[test]
    fn failed_migration_leaves_nothing_and_names_itself() {
        let conn = Connection::open_in_memory().unwrap();

        let error = run_migrations(&conn, &[A, C]).unwrap_err();

        assert!(format!("{error:#}").contains("create_c_then_fail"));
        assert!(!table_exists(&conn, "c").unwrap());
        assert_eq!(recorded(&conn), vec![1]);
    }

    #[test]
    fn refuses_a_library_from_a_newer_curria_without_changing_it() {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn, &[A, B]).unwrap();

        let error = run_migrations(&conn, &[A, C]).unwrap_err();

        assert!(error.to_string().contains("newer curria"));
        assert!(!table_exists(&conn, "c").unwrap());
        assert_eq!(recorded(&conn), vec![1, 2]);
    }

    #[test]
    fn rejects_migrations_out_of_order() {
        let error = check_order(&[B, A]).unwrap_err();

        assert!(error.to_string().contains("out of order"));
    }

    #[test]
    fn migration_versions_are_unique_and_ascending() {
        check_order(MIGRATIONS).unwrap();
    }
}

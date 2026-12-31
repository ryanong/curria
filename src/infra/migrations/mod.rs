//! The schema: `schema.sql` for new libraries, migrations for existing ones.
//!
//! A new library is built from `schema.sql` and records every migration it
//! includes. An existing library records each migration it has applied in
//! `schema_migrations`; opening it runs the ones it has not recorded, in
//! version order, each in its own transaction with its record. Migrations
//! live one per file, named `<version>_<name>.rs`, with a `YYYYMMDDHHMM`
//! version so changes made in parallel do not collide. A migration is never
//! edited once shipped: add a new one, then regenerate `schema.sql` with
//! `UPDATE_SCHEMA=1 cargo test --lib schema_file`.
//!
//! The history before 202612250001 was squashed into `schema.sql`; libraries
//! from before that point that had not applied all of it can't be opened.

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, params};
use std::collections::BTreeSet;

use crate::infra::schema::SCHEMA;

#[cfg(any(test, feature = "lab"))]
pub(crate) mod helpers;

#[path = "202612282000_create_chosen_tempos.rs"]
mod create_chosen_tempos;
#[path = "202612252300_create_fingerprints_table.rs"]
mod create_fingerprints_table;
#[path = "202612252100_create_measured_tempo_tables.rs"]
mod create_measured_tempo_tables;
#[path = "202612251900_create_reanalysis_requests_table.rs"]
mod create_reanalysis_requests_table;
#[path = "202612261200_create_set_folders.rs"]
mod create_set_folders;
#[path = "202612260000_create_song_matching_tables.rs"]
mod create_song_matching_tables;
#[path = "202612291200_date_hidden_songs.rs"]
mod date_hidden_songs;
#[path = "202612271000_date_set_and_sound_tag_changes.rs"]
mod date_set_and_sound_tag_changes;
#[path = "202612252330_drop_watched_folders.rs"]
mod drop_watched_folders;
#[path = "202612302000_give_sound_tags_a_line.rs"]
mod give_sound_tags_a_line;
#[path = "202612292200_mark_written_estimates.rs"]
mod mark_written_estimates;
#[path = "202612281000_store_intensity_level_ingredients.rs"]
mod store_intensity_level_ingredients;
#[path = "202612261500_store_reviewed_sets_as_set.rs"]
mod store_reviewed_sets_as_set;
#[path = "202612301600_store_two_embeddings_per_window.rs"]
mod store_two_embeddings_per_window;

type Run = fn(&Connection, &mut Vec<String>) -> Result<()>;

pub struct Migration {
    pub version: i64,
    pub name: &'static str,
    run: Run,
}

/// Migrations added since the squash, in version order. A new library gets
/// them from `schema.sql`; an existing one runs those it has not recorded.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 202612251900,
        name: "create_reanalysis_requests_table",
        run: create_reanalysis_requests_table::run,
    },
    Migration {
        version: 202612252100,
        name: "create_measured_tempo_tables",
        run: create_measured_tempo_tables::run,
    },
    Migration {
        version: 202612252300,
        name: "create_fingerprints_table",
        run: create_fingerprints_table::run,
    },
    Migration {
        version: 202612252330,
        name: "drop_watched_folders",
        run: drop_watched_folders::run,
    },
    Migration {
        version: 202612260000,
        name: "create_song_matching_tables",
        run: create_song_matching_tables::run,
    },
    Migration {
        version: 202612261200,
        name: "create_set_folders",
        run: create_set_folders::run,
    },
    Migration {
        version: 202612261500,
        name: "store_reviewed_sets_as_set",
        run: store_reviewed_sets_as_set::run,
    },
    Migration {
        version: 202612271000,
        name: "date_set_and_sound_tag_changes",
        run: date_set_and_sound_tag_changes::run,
    },
    Migration {
        version: 202612281000,
        name: "store_intensity_level_ingredients",
        run: store_intensity_level_ingredients::run,
    },
    Migration {
        version: 202612282000,
        name: "create_chosen_tempos",
        run: create_chosen_tempos::run,
    },
    Migration {
        version: 202612291200,
        name: "date_hidden_songs",
        run: date_hidden_songs::run,
    },
    Migration {
        version: 202612292200,
        name: "mark_written_estimates",
        run: mark_written_estimates::run,
    },
    Migration {
        version: 202612301600,
        name: "store_two_embeddings_per_window",
        run: store_two_embeddings_per_window::run,
    },
    Migration {
        version: 202612302000,
        name: "give_sound_tags_a_line",
        run: give_sound_tags_a_line::run,
    },
];

/// The migrations folded into `schema.sql` when the history was squashed. A
/// library that recorded all of them is at the squash point.
const SQUASHED: &[i64] = &[
    202612190000,
    202612190001,
    202612190002,
    202612190003,
    202612190004,
    202612190005,
    202612190006,
    202612190007,
    202612190008,
    202612190009,
    202612190010,
    202612190011,
    202612190012,
    202612190013,
    202612190014,
    202612190015,
    202612190016,
    202612190017,
    202612190018,
    202612190019,
    202612190020,
    202612190021,
    202612190022,
    202612190023,
    202612191700,
    202612191800,
    202612191801,
    202612191802,
    202612191900,
    202612201000,
    202612250000,
    202612250001,
];

/// Bring a library's schema up to date, returning messages the migrations
/// produced for the caller to show.
pub fn run(conn: &Connection) -> Result<Vec<String>> {
    run_migrations(conn, SCHEMA, MIGRATIONS)
}

fn run_migrations(
    conn: &Connection,
    schema: &str,
    migrations: &[Migration],
) -> Result<Vec<String>> {
    check_order(migrations)?;
    if is_empty(conn)? {
        load_schema(conn, schema, migrations)?;
    }
    create_schema_migrations(conn)?;
    let applied = applied_versions(conn)?;
    refuse_from_before_the_squash(&applied)?;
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

/// Whether the database holds no tables at all: a library not made yet.
fn is_empty(conn: &Connection) -> Result<bool> {
    let objects: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'",
        [],
        |row| row.get(0),
    )?;
    Ok(objects == 0)
}

/// Build a new library from the schema file, recording every migration it
/// already includes. All or nothing.
fn load_schema(conn: &Connection, schema: &str, migrations: &[Migration]) -> Result<()> {
    let transaction = conn.unchecked_transaction()?;
    transaction
        .execute_batch(schema)
        .context("Failed to create the library from schema.sql")?;
    create_schema_migrations(&transaction)?;
    let included = SQUASHED
        .iter()
        .copied()
        .chain(migrations.iter().map(|m| m.version));
    for version in included {
        transaction.execute(
            "INSERT INTO schema_migrations (version) VALUES (?1)",
            params![version],
        )?;
    }
    Ok(transaction.commit()?)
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

fn refuse_from_before_the_squash(applied: &BTreeSet<i64>) -> Result<()> {
    if SQUASHED.iter().all(|version| applied.contains(version)) {
        return Ok(());
    }
    bail!(
        "This library is from before curria's schema was squashed, and this version \
         can't open it."
    )
}

fn refuse_unknown_versions(applied: &BTreeSet<i64>, migrations: &[Migration]) -> Result<()> {
    let known: BTreeSet<i64> = SQUASHED
        .iter()
        .copied()
        .chain(migrations.iter().map(|m| m.version))
        .collect();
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

    const BASE: &str = "CREATE TABLE base (id INTEGER);";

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

    fn recorded_since_the_squash(conn: &Connection) -> Vec<i64> {
        applied_versions(conn)
            .unwrap()
            .into_iter()
            .filter(|version| !SQUASHED.contains(version))
            .collect()
    }

    fn library_at_the_squash() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        run_migrations(&conn, BASE, &[]).unwrap();
        conn
    }

    #[test]
    fn a_new_library_is_built_from_the_schema_without_running_migrations() {
        let conn = Connection::open_in_memory().unwrap();

        let notices = run_migrations(&conn, BASE, &[A, B]).unwrap();

        assert!(notices.is_empty());
        assert!(table_exists(&conn, "base").unwrap());
        assert!(!table_exists(&conn, "b").unwrap());
        assert_eq!(recorded_since_the_squash(&conn), vec![1, 2]);
        assert_eq!(applied_versions(&conn).unwrap().len(), SQUASHED.len() + 2);
    }

    #[test]
    fn a_failed_load_leaves_no_tables() {
        let conn = Connection::open_in_memory().unwrap();

        let error = run_migrations(&conn, "CREATE TABLE ok (id); NOT SQL;", &[]).unwrap_err();

        assert!(format!("{error:#}").contains("schema.sql"));
        assert!(is_empty(&conn).unwrap());
    }

    #[test]
    fn runs_only_pending_migrations() {
        let conn = library_at_the_squash();
        run_migrations(&conn, BASE, &[A]).unwrap();

        let notices = run_migrations(&conn, BASE, &[A, B]).unwrap();

        assert_eq!(notices, vec!["made b".to_string()]);
        assert_eq!(recorded_since_the_squash(&conn), vec![1, 2]);
    }

    #[test]
    fn skips_recorded_migrations() {
        let conn = library_at_the_squash();
        run_migrations(&conn, BASE, &[A, B]).unwrap();

        let notices = run_migrations(&conn, BASE, &[A, B]).unwrap();

        assert!(notices.is_empty());
    }

    #[test]
    fn failed_migration_leaves_nothing_and_names_itself() {
        let conn = library_at_the_squash();

        let error = run_migrations(&conn, BASE, &[A, C]).unwrap_err();

        assert!(format!("{error:#}").contains("create_c_then_fail"));
        assert!(!table_exists(&conn, "c").unwrap());
        assert_eq!(recorded_since_the_squash(&conn), vec![1]);
    }

    #[test]
    fn refuses_a_library_from_a_newer_curria_without_changing_it() {
        let conn = library_at_the_squash();
        run_migrations(&conn, BASE, &[A, B]).unwrap();

        let error = run_migrations(&conn, BASE, &[A, C]).unwrap_err();

        assert!(error.to_string().contains("newer curria"));
        assert!(!table_exists(&conn, "c").unwrap());
        assert_eq!(recorded_since_the_squash(&conn), vec![1, 2]);
    }

    #[test]
    fn a_library_at_the_squash_opens_with_its_data() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SQUASH_POINT).unwrap();
        conn.execute_batch("INSERT INTO tracks (path) VALUES ('/song.m4a');")
            .unwrap();
        create_schema_migrations(&conn).unwrap();
        for version in SQUASHED {
            conn.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [version],
            )
            .unwrap();
        }

        run_migrations(&conn, SCHEMA, MIGRATIONS).unwrap();

        let path: String = conn
            .query_row("SELECT path FROM tracks", [], |row| row.get(0))
            .unwrap();
        assert_eq!(path, "/song.m4a");
    }

    #[test]
    fn sets_from_before_folders_keep_their_songs_and_have_no_folder() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SQUASH_POINT).unwrap();
        conn.execute_batch(
            "INSERT INTO tracks (id, path) VALUES (1, '/song.m4a');
             INSERT INTO sets (id, name) VALUES (7, 'Friday');
             INSERT INTO set_sections (set_id, position, name) VALUES (7, 0, 'Beginning');
             INSERT INTO set_songs (set_id, section, position, track_id) VALUES (7, 0, 0, 1);",
        )
        .unwrap();
        create_schema_migrations(&conn).unwrap();
        for version in SQUASHED {
            conn.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [version],
            )
            .unwrap();
        }

        run_migrations(&conn, SCHEMA, MIGRATIONS).unwrap();

        let sets = crate::sets::SetRepository::new(&conn).list().unwrap();
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].songs, [crate::catalog::TrackId(1)]);
        assert_eq!(sets[0].folder, None);
    }

    #[test]
    fn sets_from_before_change_dates_were_changed_when_created() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SQUASH_POINT).unwrap();
        conn.execute_batch(
            "INSERT INTO tracks (id, path) VALUES (1, '/song.m4a');
             INSERT INTO sets (id, name, created_at) VALUES (7, 'Friday', '2026-12-20 10:00:00');
             INSERT INTO sound_tag_switches (term, track_id, is_on) VALUES ('piano', 1, 1);",
        )
        .unwrap();
        create_schema_migrations(&conn).unwrap();
        for version in SQUASHED {
            conn.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [version],
            )
            .unwrap();
        }

        run_migrations(&conn, SCHEMA, MIGRATIONS).unwrap();

        let changed: String = conn
            .query_row("SELECT updated_at FROM sets", [], |row| row.get(0))
            .unwrap();
        let switched: Option<String> = conn
            .query_row("SELECT switched_at FROM sound_tag_switches", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(changed, "2026-12-20 10:00:00");
        assert_eq!(switched, None);
    }

    #[test]
    fn playlists_reviewed_before_the_rename_keep_their_choice_and_date() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SQUASH_POINT).unwrap();
        conn.execute_batch(
            "INSERT INTO playlist_reviews VALUES
                 ('friday', 'journey', '2026-12-20 10:00:00'),
                 ('techno', 'tag', '2026-12-21 11:00:00');",
        )
        .unwrap();
        create_schema_migrations(&conn).unwrap();
        for version in SQUASHED {
            conn.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [version],
            )
            .unwrap();
        }

        run_migrations(&conn, SCHEMA, MIGRATIONS).unwrap();

        let reviews: Vec<(String, String, String)> = conn
            .prepare("SELECT * FROM playlist_reviews ORDER BY home_playlist_id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let review = |id: &str, choice: &str, at: &str| (id.into(), choice.into(), at.into());
        assert_eq!(
            reviews,
            [
                review("friday", "set", "2026-12-20 10:00:00"),
                review("techno", "tag", "2026-12-21 11:00:00"),
            ]
        );
    }

    #[test]
    fn refuses_a_library_from_before_versioned_migrations_without_changing_it() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE tracks (id INTEGER);")
            .unwrap();

        let error = run_migrations(&conn, SCHEMA, MIGRATIONS).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("before curria's schema was squashed")
        );
        assert!(!table_exists(&conn, "labels").unwrap());
    }

    #[test]
    fn refuses_a_library_that_applied_only_part_of_the_squashed_history() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE tracks (id INTEGER);")
            .unwrap();
        create_schema_migrations(&conn).unwrap();
        for version in &SQUASHED[..SQUASHED.len() / 2] {
            conn.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [version],
            )
            .unwrap();
        }

        let error = run_migrations(&conn, SCHEMA, MIGRATIONS).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("before curria's schema was squashed")
        );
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

    /// The library's structure at the squash, frozen.
    const SQUASH_POINT: &str = include_str!("squash_point.sql");

    /// `schema.sql` must be the squash point with every later migration
    /// applied. `UPDATE_SCHEMA=1` rewrites it.
    #[test]
    fn schema_file_matches_the_migrations() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(SQUASH_POINT).unwrap();
        create_schema_migrations(&conn).unwrap();
        for version in SQUASHED {
            conn.execute(
                "INSERT INTO schema_migrations (version) VALUES (?1)",
                [version],
            )
            .unwrap();
        }
        run_migrations(&conn, SCHEMA, MIGRATIONS).unwrap();
        let migrated = crate::infra::schema::dump(&conn).unwrap();

        if std::env::var("UPDATE_SCHEMA").is_ok() {
            std::fs::write(
                concat!(env!("CARGO_MANIFEST_DIR"), "/src/infra/schema.sql"),
                &migrated,
            )
            .unwrap();
            return;
        }
        assert!(
            migrated == SCHEMA,
            "schema.sql is out of date: run UPDATE_SCHEMA=1 cargo test --lib schema_file"
        );
    }

    #[test]
    fn new_and_upgraded_libraries_agree() {
        let new = Connection::open_in_memory().unwrap();
        run(&new).unwrap();
        let upgraded = Connection::open_in_memory().unwrap();
        upgraded.execute_batch(SQUASH_POINT).unwrap();
        create_schema_migrations(&upgraded).unwrap();
        for version in SQUASHED {
            upgraded
                .execute(
                    "INSERT INTO schema_migrations (version) VALUES (?1)",
                    [version],
                )
                .unwrap();
        }
        run(&upgraded).unwrap();

        assert_eq!(
            crate::infra::schema::dump(&new).unwrap(),
            crate::infra::schema::dump(&upgraded).unwrap()
        );
        assert_eq!(
            applied_versions(&new).unwrap(),
            applied_versions(&upgraded).unwrap()
        );
    }
}

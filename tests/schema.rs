//! A library from before migrations were recorded opens with its data.

use curria::Library;
use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::sets::Place;

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            ..Default::default()
        })
        .unwrap()
}

fn recorded_versions(library: &Library) -> Vec<i64> {
    library
        .db()
        .conn()
        .prepare("SELECT version FROM schema_migrations ORDER BY version")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn a_library_from_before_recorded_migrations_keeps_its_data_and_records_every_migration() {
    let path = std::env::temp_dir().join(format!("curria-unversioned-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let library = Library::open_with(&path, Default::default()).unwrap();
    let song = add_track(&library, "/music/a.mp3");
    library
        .catalog()
        .assign(song, "flow", Fit::new(4).unwrap())
        .unwrap();
    let mut set = library.sets().create("Sunday").unwrap();
    set.place(song, Place::new(0, 0)).unwrap();
    library.save_set(&set).unwrap();
    let every_version = recorded_versions(&library);
    library
        .db()
        .conn()
        .execute_batch("DROP TABLE schema_migrations")
        .unwrap();
    drop(library);

    let upgraded = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(upgraded.catalog().labels_for(song).unwrap()[0].name, "flow");
    assert_eq!(upgraded.sets().open(set.id).unwrap(), set);
    assert_eq!(recorded_versions(&upgraded), every_version);
    let _ = std::fs::remove_file(&path);
}

//! A song the home no longer holds is missing: it keeps what it had, but no
//! work or result reaches it until it comes back.

use curria::Library;
use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::{embedding, features};

fn song(library: &Library, name: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.m4a"),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

/// A library holding one shown and one missing song.
fn shown_and_missing() -> (Library, TrackId, TrackId) {
    let library = Library::in_memory().unwrap();
    let shown = song(&library, "shown");
    let missing = song(&library, "missing");
    library
        .catalog()
        .mark_absent_except(&[shown].into())
        .unwrap();
    (library, shown, missing)
}

fn ids<T>(items: Vec<T>, id: impl Fn(&T) -> TrackId) -> Vec<TrackId> {
    items.iter().map(id).collect()
}

#[test]
fn a_missing_song_does_not_train() {
    let (library, shown, missing) = shown_and_missing();
    library
        .labels()
        .assign(shown, "flowing", Fit::new(5).unwrap())
        .unwrap();
    library
        .labels()
        .assign(missing, "flowing", Fit::new(5).unwrap())
        .unwrap();

    let training = library.labels().training_set(None).unwrap();

    assert_eq!(ids(training, |(source, _)| source.id), vec![shown]);
}

#[test]
fn a_missing_song_is_not_classified() {
    let (library, shown, _missing) = shown_and_missing();

    let unscored = library.scores().tracks_unscored_by(1).unwrap();

    assert_eq!(unscored, vec![shown]);
}

#[test]
fn a_missing_song_is_not_analyzed() {
    let (library, shown, _missing) = shown_and_missing();

    let features = library
        .features()
        .tracks_needing_features(features::VERSION)
        .unwrap();
    let intensity = library
        .intensity()
        .tracks_needing_intensity(features::INTENSITY_VERSION)
        .unwrap();

    assert_eq!(ids(features, |source| source.id), vec![shown]);
    assert_eq!(ids(intensity, |source| source.id), vec![shown]);
}

#[test]
fn a_missing_song_is_not_listened_to() {
    let (library, shown, _missing) = shown_and_missing();

    let clap = library
        .embeddings()
        .tracks_needing_embeddings(embedding::VERSION)
        .unwrap();
    let muq = library
        .muq_embeddings()
        .tracks_needing_embeddings(embedding::MUQ_VERSION)
        .unwrap();

    assert_eq!(ids(clap, |source| source.id), vec![shown]);
    assert_eq!(ids(muq, |source| source.id), vec![shown]);
}

fn intensity_version(library: &Library, song: TrackId) -> Option<i64> {
    library
        .db()
        .conn()
        .query_row(
            "SELECT version FROM intensity_curves WHERE track_id = ?1",
            [song],
            |r| r.get(0),
        )
        .ok()
}

fn give_intensity(library: &Library, song: TrackId, version: i64) {
    library
        .db()
        .conn()
        .execute(
            "INSERT INTO intensity_curves (track_id, version, curve) VALUES (?1, ?2, '[]')",
            rusqlite::params![song, version],
        )
        .unwrap();
}

#[test]
fn a_missing_song_loses_old_results_but_keeps_its_tags() {
    let (library, _shown, missing) = shown_and_missing();
    library
        .labels()
        .assign(missing, "flowing", Fit::new(5).unwrap())
        .unwrap();
    give_intensity(&library, missing, features::INTENSITY_VERSION - 1);

    library.clean_missing_results().run().unwrap();

    assert_eq!(intensity_version(&library, missing), None);
    assert_eq!(library.labels().labels_for(missing).unwrap().len(), 1);
}

#[test]
fn a_missing_song_keeps_current_results() {
    let (library, _shown, missing) = shown_and_missing();
    give_intensity(&library, missing, features::INTENSITY_VERSION);

    library.clean_missing_results().run().unwrap();

    assert_eq!(
        intensity_version(&library, missing),
        Some(features::INTENSITY_VERSION)
    );
}

#[test]
fn a_shown_song_keeps_old_results() {
    let (library, shown, _missing) = shown_and_missing();
    give_intensity(&library, shown, features::INTENSITY_VERSION - 1);

    library.clean_missing_results().run().unwrap();

    assert_eq!(
        intensity_version(&library, shown),
        Some(features::INTENSITY_VERSION - 1)
    );
}

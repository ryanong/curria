//! A missing song that turns up in the home again, as a new track, comes back
//! with what it kept.

use curria::Library;
use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::embedding::VERSION;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::features::fingerprint_repository::FingerprintRepository;
use curria::features::{self, AudioFeatures, analyze_file};
use curria::sets::Place;

const FEATURES: &str = include_str!("fixtures/tone.mp3.features.json");

fn measure_onsets(library: &Library, track: TrackId, onset_rate: f32) {
    let mut features: AudioFeatures = serde_json::from_str(FEATURES).unwrap();
    features.onset_rate = onset_rate;
    library
        .features()
        .upsert(track, &features, features::VERSION)
        .unwrap();
}

fn fixture(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// A track with the fingerprint of `fixture` and the matching embedding `matching`.
fn heard_song(
    library: &Library,
    home_id: &str,
    path: &str,
    fixture_name: &str,
    matching: [f32; 2],
) -> TrackId {
    let meta = TrackMetadata {
        path: path.into(),
        title: Some(home_id.into()),
        duration_secs: Some(12.1),
        ..Default::default()
    };
    let id = library.catalog().sync_track(home_id, &meta).unwrap().id;
    let print = analyze_file(&fixture(fixture_name)).unwrap().fingerprint;
    FingerprintRepository::new(library.db().conn())
        .write(id, &print, 4)
        .unwrap();
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: matching.to_vec(),
        tagging: Vec::new(),
    };
    library
        .embeddings()
        .write(id, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
        .unwrap();
    id
}

/// A missing folder song, tagged and in a set, and its re-encode now in Music.
fn missing_and_imported(new_sound: [f32; 2]) -> (Library, TrackId, TrackId) {
    let library = Library::in_memory().unwrap();
    let missing = heard_song(
        &library,
        "folder:/nico/intro.m4a",
        "/nico/intro.m4a",
        "intro.m4a",
        [1.0, 0.0],
    );
    library
        .labels()
        .assign(missing, "flowing", Fit::new(5).unwrap())
        .unwrap();
    let mut set = library.sets().create("Friday").unwrap();
    set.place(missing, Place::new(0, 0)).unwrap();
    library.sets().replace(&set).unwrap();
    library
        .catalog()
        .mark_absent_except(&Default::default())
        .unwrap();
    let new = heard_song(
        &library,
        "MUSIC-1",
        "/music/Intro.m4a",
        "audio/intro_96k.m4a",
        new_sound,
    );
    (library, missing, new)
}

#[test]
fn a_song_whose_new_copy_was_hidden_comes_back_hidden() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    library.catalog().hide(new).unwrap();

    library.match_songs().run().unwrap();

    assert!(library.catalog().hidden().unwrap().contains_key(&missing));
}

#[test]
fn an_imported_song_comes_back_with_its_tags_and_set_place() {
    let (library, missing, _new) = missing_and_imported([0.999, 0.045]);

    let report = library.match_songs().run().unwrap();

    assert_eq!(report.matched, 1);
    let shown: Vec<_> = library
        .catalog()
        .tracks()
        .unwrap()
        .iter()
        .map(|t| t.id())
        .collect();
    assert_eq!(shown, vec![missing]);
    assert_eq!(
        library.labels().labels_for(missing).unwrap()[0].name,
        "flowing"
    );
    let set = library.sets().list().unwrap();
    assert_eq!(
        library
            .sets()
            .open(set[0].id)
            .unwrap()
            .songs()
            .collect::<Vec<_>>(),
        vec![missing]
    );
}

#[test]
fn a_matched_song_takes_the_home_identity_and_the_new_row_is_gone() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);

    library.match_songs().run().unwrap();

    assert_eq!(
        library.catalog().home_track_id(missing).unwrap().as_deref(),
        Some("MUSIC-1")
    );
    assert!(library.catalog().track(new).unwrap().is_none());
}

#[test]
fn a_matched_song_keeps_its_sound_tags() {
    let (library, missing, _new) = missing_and_imported([0.999, 0.045]);
    let conn = library.db().conn();
    conn.execute_batch(&format!(
        "INSERT INTO sound_tags (term, threshold) VALUES ('drums', 0.5);
         INSERT INTO sound_tag_members (term, track_id) VALUES ('drums', {});",
        missing.0
    ))
    .unwrap();

    library.match_songs().run().unwrap();

    let members: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sound_tag_members WHERE track_id = ?1",
            [missing],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(members, 1);
}

#[test]
fn a_matched_songs_old_analysis_is_replaced_by_the_new() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    measure_onsets(&library, missing, 2.0);
    measure_onsets(&library, new, 3.0);

    library.match_songs().run().unwrap();

    assert_eq!(
        library.features().get(missing).unwrap().unwrap().onset_rate,
        3.0
    );
}

#[test]
fn a_matched_songs_old_listening_is_replaced_by_the_new() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    let heard_in_new = library.embeddings().mean_embedding(new).unwrap();

    library.match_songs().run().unwrap();

    assert_eq!(
        library.embeddings().mean_embedding(missing).unwrap(),
        heard_in_new
    );
}

#[test]
fn a_matched_song_keeps_its_analysis_when_the_new_copy_has_none() {
    let (library, missing, _new) = missing_and_imported([0.999, 0.045]);
    measure_onsets(&library, missing, 2.0);

    library.match_songs().run().unwrap();

    assert_eq!(
        library.features().get(missing).unwrap().unwrap().onset_rate,
        2.0
    );
}

#[test]
fn a_version_that_sounds_different_is_reported_unclear_and_left_alone() {
    let (library, missing, new) = missing_and_imported([0.95, 0.312]);

    let report = library.match_songs().run().unwrap();

    assert_eq!(report.matched, 0);
    assert_eq!(report.unclear.len(), 1);
    assert_eq!(
        (
            report.unclear[0].missing.as_str(),
            report.unclear[0].new.as_str()
        ),
        ("folder:/nico/intro.m4a", "MUSIC-1")
    );
    assert!(library.catalog().track(missing).unwrap().is_some());
    assert!(library.catalog().track(new).unwrap().is_some());
}

#[test]
fn a_new_song_is_compared_only_once() {
    let (library, _missing, _new) = missing_and_imported([0.95, 0.312]);
    library.match_songs().run().unwrap();

    let report = library.match_songs().run().unwrap();

    assert_eq!((report.matched, report.unclear.len()), (0, 1));
}

fn fit_of(library: &Library, track: TrackId, tag: &str) -> Option<Fit> {
    library
        .labels()
        .labels_for(track)
        .unwrap()
        .into_iter()
        .find(|label| label.name == tag)
        .and_then(|label| label.fit)
}

#[test]
fn a_matched_song_gains_the_tags_given_to_its_new_copy() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    library
        .labels()
        .assign(new, "staccato", Fit::new(4).unwrap())
        .unwrap();

    library.match_songs().run().unwrap();

    assert_eq!(
        fit_of(&library, missing, "staccato"),
        Some(Fit::new(4).unwrap())
    );
}

#[test]
fn a_matched_song_keeps_its_own_rating_over_its_new_copys() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    library
        .labels()
        .assign(new, "flowing", Fit::new(2).unwrap())
        .unwrap();

    library.match_songs().run().unwrap();

    assert_eq!(
        fit_of(&library, missing, "flowing"),
        Some(Fit::new(5).unwrap())
    );
}

#[test]
fn a_rating_of_the_new_copy_replaces_a_suggestion_on_the_matched_song() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    library.labels().suggest(missing, "staccato").unwrap();
    library
        .labels()
        .assign(new, "staccato", Fit::new(4).unwrap())
        .unwrap();

    library.match_songs().run().unwrap();

    assert_eq!(
        fit_of(&library, missing, "staccato"),
        Some(Fit::new(4).unwrap())
    );
}

#[test]
fn a_rating_that_came_with_the_new_copy_can_be_undone() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    library
        .labels()
        .assign(new, "staccato", Fit::new(2).unwrap())
        .unwrap();
    library
        .labels()
        .rate(new, "staccato", Fit::new(4).unwrap())
        .unwrap();
    library.match_songs().run().unwrap();

    library.labels().undo_rating(missing, "staccato").unwrap();

    assert_eq!(
        fit_of(&library, missing, "staccato"),
        Some(Fit::new(2).unwrap())
    );
}

#[test]
fn a_matched_song_takes_its_new_copys_place_in_a_set() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    let mut set = library.sets().create("Sunday").unwrap();
    set.place(new, Place::new(0, 0)).unwrap();
    library.sets().replace(&set).unwrap();

    library.match_songs().run().unwrap();

    let songs: Vec<_> = library.sets().open(set.id).unwrap().songs().collect();
    assert_eq!(songs, vec![missing]);
}

#[test]
fn a_set_holding_both_copies_keeps_the_matched_songs_place() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    let mut set = library.sets().create("Sunday").unwrap();
    set.place(new, Place::new(0, 0)).unwrap();
    set.place(missing, Place::new(0, 1)).unwrap();
    library.sets().replace(&set).unwrap();

    library.match_songs().run().unwrap();

    let places = library.sets().places_of(missing).unwrap();
    let sunday = places.iter().find(|place| place.set == set.id).unwrap();
    assert_eq!(sunday.place, 1);
}

#[test]
fn a_matched_song_takes_the_sound_tag_switches_of_its_new_copy() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    let conn = library.db().conn();
    conn.execute(
        "INSERT INTO sound_tag_switches (term, track_id, is_on) VALUES ('drums', ?1, 1)",
        [new],
    )
    .unwrap();

    library.match_songs().run().unwrap();

    let is_on: bool = conn
        .query_row(
            "SELECT is_on FROM sound_tag_switches WHERE term = 'drums' AND track_id = ?1",
            [missing],
            |row| row.get(0),
        )
        .unwrap();
    assert!(is_on);
}

#[test]
fn a_matched_song_takes_the_tempo_set_on_its_new_copy() {
    let (library, missing, new) = missing_and_imported([0.999, 0.045]);
    library.choose_tempo().set(new, 71).unwrap();

    library.match_songs().run().unwrap();

    assert_eq!(library.tempos().chosen().unwrap(), [(missing, 71)].into());
}

#[test]
fn a_matched_song_keeps_the_tempo_set_before_it_was_missing() {
    let (library, missing, _new) = missing_and_imported([0.999, 0.045]);
    library
        .db()
        .conn()
        .execute(
            "INSERT INTO chosen_tempos (track_id, bpm) VALUES (?1, 71)",
            [missing],
        )
        .unwrap();

    library.match_songs().run().unwrap();

    assert_eq!(
        library.tempos().shown().unwrap()[&missing].bpm(),
        Some(71.0)
    );
}

#[test]
fn a_song_missing_before_the_listening_version_went_up_is_still_matched() {
    let (library, missing, _new) = missing_and_imported([0.999, 0.045]);
    library
        .db()
        .conn()
        .execute(
            "UPDATE track_embeddings SET analyzer_version = ?1 WHERE track_id = ?2",
            rusqlite::params![VERSION - 1, missing],
        )
        .unwrap();
    library.clean_missing_results().run().unwrap();

    let report = library.match_songs().run().unwrap();

    assert_eq!(report.matched, 1);
}

//! A hidden song that turns up in the home again, as a new track, comes back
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

/// A track with the fingerprint of `fixture` and the CLAP embedding `clap`.
fn heard_song(
    library: &Library,
    home_id: &str,
    path: &str,
    fixture_name: &str,
    clap: [f32; 2],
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
        embedding: clap.to_vec(),
    };
    library
        .embeddings()
        .write(id, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
        .unwrap();
    id
}

/// A hidden folder song, tagged and in a set, and its re-encode now in Music.
fn hidden_and_imported(new_clap: [f32; 2]) -> (Library, TrackId, TrackId) {
    let library = Library::in_memory().unwrap();
    let hidden = heard_song(
        &library,
        "folder:/nico/intro.m4a",
        "/nico/intro.m4a",
        "intro.m4a",
        [1.0, 0.0],
    );
    library
        .labels()
        .assign(hidden, "flowing", Fit::new(5).unwrap())
        .unwrap();
    let mut set = library.sets().create("Friday").unwrap();
    set.place(hidden, Place::new(0, 0)).unwrap();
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
        new_clap,
    );
    (library, hidden, new)
}

#[test]
fn an_imported_song_comes_back_with_its_tags_and_set_place() {
    let (library, hidden, _new) = hidden_and_imported([0.999, 0.045]);

    let report = library.match_songs().run().unwrap();

    assert_eq!(report.matched, 1);
    let shown: Vec<_> = library
        .catalog()
        .tracks()
        .unwrap()
        .iter()
        .map(|t| t.id())
        .collect();
    assert_eq!(shown, vec![hidden]);
    assert_eq!(
        library.labels().labels_for(hidden).unwrap()[0].name,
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
        vec![hidden]
    );
}

#[test]
fn a_matched_song_takes_the_home_identity_and_the_new_row_is_gone() {
    let (library, hidden, new) = hidden_and_imported([0.999, 0.045]);

    library.match_songs().run().unwrap();

    assert_eq!(
        library.catalog().home_track_id(hidden).unwrap().as_deref(),
        Some("MUSIC-1")
    );
    assert!(library.catalog().track(new).unwrap().is_none());
}

#[test]
fn a_matched_song_keeps_its_sound_tags() {
    let (library, hidden, _new) = hidden_and_imported([0.999, 0.045]);
    let conn = library.db().conn();
    conn.execute_batch(&format!(
        "INSERT INTO sound_tags (term) VALUES ('drums');
         INSERT INTO sound_tag_members (term, track_id) VALUES ('drums', {});",
        hidden.0
    ))
    .unwrap();

    library.match_songs().run().unwrap();

    let members: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sound_tag_members WHERE track_id = ?1",
            [hidden],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(members, 1);
}

#[test]
fn a_matched_songs_old_analysis_is_replaced_by_the_new() {
    let (library, hidden, new) = hidden_and_imported([0.999, 0.045]);
    measure_onsets(&library, hidden, 2.0);
    measure_onsets(&library, new, 3.0);

    library.match_songs().run().unwrap();

    assert_eq!(
        library.features().get(hidden).unwrap().unwrap().onset_rate,
        3.0
    );
}

#[test]
fn a_matched_songs_old_listening_is_replaced_by_the_new() {
    let (library, hidden, new) = hidden_and_imported([0.999, 0.045]);
    let heard_in_new = library.embeddings().mean_embedding(new).unwrap();

    library.match_songs().run().unwrap();

    assert_eq!(
        library.embeddings().mean_embedding(hidden).unwrap(),
        heard_in_new
    );
}

#[test]
fn a_matched_song_keeps_its_analysis_when_the_new_copy_has_none() {
    let (library, hidden, _new) = hidden_and_imported([0.999, 0.045]);
    measure_onsets(&library, hidden, 2.0);

    library.match_songs().run().unwrap();

    assert_eq!(
        library.features().get(hidden).unwrap().unwrap().onset_rate,
        2.0
    );
}

#[test]
fn a_version_that_sounds_different_is_reported_unclear_and_left_alone() {
    let (library, hidden, new) = hidden_and_imported([0.95, 0.312]);

    let report = library.match_songs().run().unwrap();

    assert_eq!(report.matched, 0);
    assert_eq!(report.unclear.len(), 1);
    assert_eq!(
        (
            report.unclear[0].hidden.as_str(),
            report.unclear[0].new.as_str()
        ),
        ("folder:/nico/intro.m4a", "MUSIC-1")
    );
    assert!(library.catalog().track(hidden).unwrap().is_some());
    assert!(library.catalog().track(new).unwrap().is_some());
}

#[test]
fn a_new_song_is_compared_only_once() {
    let (library, _hidden, _new) = hidden_and_imported([0.95, 0.312]);
    library.match_songs().run().unwrap();

    let report = library.match_songs().run().unwrap();

    assert_eq!((report.matched, report.unclear.len()), (0, 1));
}

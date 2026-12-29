//! Intensity: how it is stored, planned and added to a library that was
//! analyzed before it existed, and how it follows the tempo shown for a song.

use curria::catalog::{TrackId, TrackMetadata};
use curria::features::{
    INTENSITY_PARTS, INTENSITY_VERSION, IntensityCurve, LevelIngredients, MeasuredIntensity,
};
use curria::sets::song_traits::LoadSongTraits;
use curria::{Library, NoProgress, TrackOrder};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/audio/tone.mp3");

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            ..Default::default()
        })
        .unwrap()
}

fn analyze(library: &Library) {
    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();
    analyze.run(&plan, 1, &NoProgress).unwrap();
}

fn measured_at(level: f32) -> MeasuredIntensity {
    MeasuredIntensity::new(
        IntensityCurve::new([level; INTENSITY_PARTS]),
        LevelIngredients {
            percussive: 0.25,
            onsets: 0.5,
            crest_factor: 14.5,
        },
    )
}

/// Adds the fixture song with this file BPM, or changes its BPM to it.
fn set_file_bpm(library: &Library, bpm: f64) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: PATH.to_string(),
            bpm: Some(bpm),
            ..Default::default()
        })
        .unwrap()
}

fn listed_intensity(library: &Library) -> IntensityCurve {
    let listed = library.list_tracks().run(None, TrackOrder::Id).unwrap();
    listed[0].intensity.unwrap()
}

/// What an analysis pass would measure, as (track, features, intensity).
fn planned(library: &Library) -> Vec<(TrackId, bool, bool)> {
    let plan = library.analyze().plan(false).unwrap();
    plan.tracks
        .iter()
        .map(|t| (t.source.id, t.needs_features, t.needs_intensity))
        .collect()
}

/// The stored feature row, including when it was written.
fn feature_row(library: &Library) -> (String, i64, String) {
    library
        .db()
        .conn()
        .query_row(
            "SELECT features, analyzer_version, created_at FROM audio_features",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap()
}

#[test]
fn a_batch_returns_each_tracks_intensity_and_leaves_out_tracks_without_one() {
    let library = Library::in_memory().unwrap();
    let calm = add_track(&library, "/music/calm.mp3");
    let intense = add_track(&library, "/music/intense.mp3");
    let unmeasured = add_track(&library, "/music/unmeasured.mp3");
    library
        .intensity()
        .write(calm, &measured_at(12.5), INTENSITY_VERSION)
        .unwrap();
    library
        .intensity()
        .write(intense, &measured_at(80.0), INTENSITY_VERSION)
        .unwrap();

    let measured = library
        .intensity()
        .for_tracks(&[calm, intense, unmeasured])
        .unwrap();

    assert_eq!(measured[&calm], measured_at(12.5));
    assert_eq!(measured[&intense], measured_at(80.0));
    assert!(!measured.contains_key(&unmeasured));
}

#[test]
fn a_curve_on_an_older_scale_is_not_returned_and_is_measured_again() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, PATH);
    analyze(&library);
    library
        .intensity()
        .write(track, &measured_at(50.0), INTENSITY_VERSION - 1)
        .unwrap();

    assert!(library.intensity().for_tracks(&[track]).unwrap().is_empty());
    assert_eq!(planned(&library), vec![(track, false, true)]);
}

#[test]
fn analysis_adds_intensity_without_rewriting_current_features() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, PATH);
    analyze(&library);
    library
        .db()
        .conn()
        .execute_batch(
            "DELETE FROM intensity_curves;
             UPDATE audio_features SET created_at = '2026-01-01 00:00:00';",
        )
        .unwrap();
    let before = feature_row(&library);
    assert_eq!(planned(&library), vec![(track, false, true)]);

    analyze(&library);

    assert!(
        library
            .intensity()
            .for_tracks(&[track])
            .unwrap()
            .contains_key(&track)
    );
    assert_eq!(feature_row(&library), before);
}

#[test]
fn a_fully_analyzed_track_is_skipped() {
    let library = Library::in_memory().unwrap();
    add_track(&library, PATH);
    analyze(&library);

    assert_eq!(planned(&library), vec![]);
}

#[test]
fn correcting_a_songs_bpm_changes_its_intensity_without_a_new_analysis() {
    let library = Library::in_memory().unwrap();
    set_file_bpm(&library, 140.0);
    analyze(&library);
    let before = listed_intensity(&library).overall();

    set_file_bpm(&library, 70.0);

    let after = listed_intensity(&library).overall();
    assert!(after < before, "{before} then {after}");
    assert_eq!(planned(&library), vec![]);
}

#[test]
fn setting_a_songs_tempo_changes_its_intensity_without_a_new_analysis() {
    let library = Library::in_memory().unwrap();
    let song = set_file_bpm(&library, 140.0);
    analyze(&library);
    let before = listed_intensity(&library).overall();

    library.choose_tempo().set(song, 70).unwrap();

    let after = listed_intensity(&library).overall();
    assert!(after < before, "{before} then {after}");
    assert_eq!(planned(&library), vec![]);
}

#[test]
fn songs_are_sorted_by_the_bpm_shown() {
    let library = Library::in_memory().unwrap();
    let corrected = set_file_bpm(&library, 140.0);
    let other = add_track(&library, "/music/other.mp3");
    library.choose_tempo().set(other, 100).unwrap();
    library.choose_tempo().set(corrected, 70).unwrap();

    let listed = library.list_tracks().run(None, TrackOrder::Bpm).unwrap();

    let ids: Vec<_> = listed.iter().map(|song| song.track.id()).collect();
    assert_eq!(ids, [corrected, other]);
}

#[test]
fn next_song_fit_compares_the_intensity_that_is_listed() {
    let library = Library::in_memory().unwrap();
    let song = set_file_bpm(&library, 70.0);
    analyze(&library);

    let traits = LoadSongTraits::new(library.db()).run().unwrap();

    assert_eq!(traits[&song].intensity, Some(listed_intensity(&library)));
}

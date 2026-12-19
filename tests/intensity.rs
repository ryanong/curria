//! Intensity curves: how they are stored, planned and added to a library that
//! was analyzed before they existed.

use curria::catalog::{TrackId, TrackMetadata};
use curria::features::{INTENSITY_PARTS, INTENSITY_VERSION, IntensityCurve};
use curria::{Library, NoProgress};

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

fn curve_at(level: f32) -> IntensityCurve {
    IntensityCurve::new([level; INTENSITY_PARTS])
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
fn a_library_from_before_intensity_opens_and_reports_no_curves() {
    let path =
        std::env::temp_dir().join(format!("curria-before-intensity-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let library = Library::open_with(&path, Default::default()).unwrap();
    let track = add_track(&library, "/music/a.mp3");
    library
        .db()
        .conn()
        .execute_batch("DROP TABLE intensity_curves; DROP TABLE schema_migrations")
        .unwrap();
    drop(library);

    let upgraded = Library::open_with(&path, Default::default()).unwrap();

    assert!(
        upgraded
            .intensity()
            .for_tracks(&[track])
            .unwrap()
            .is_empty()
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_batch_returns_each_tracks_curve_and_leaves_out_tracks_without_one() {
    let library = Library::in_memory().unwrap();
    let calm = add_track(&library, "/music/calm.mp3");
    let intense = add_track(&library, "/music/intense.mp3");
    let unmeasured = add_track(&library, "/music/unmeasured.mp3");
    library
        .intensity()
        .write(calm, &curve_at(12.5), INTENSITY_VERSION)
        .unwrap();
    library
        .intensity()
        .write(intense, &curve_at(80.0), INTENSITY_VERSION)
        .unwrap();

    let curves = library
        .intensity()
        .for_tracks(&[calm, intense, unmeasured])
        .unwrap();

    assert_eq!(curves[&calm], curve_at(12.5));
    assert_eq!(curves[&intense].overall(), 80.0);
    assert!(!curves.contains_key(&unmeasured));
}

#[test]
fn a_curve_on_an_older_scale_is_not_returned_and_is_measured_again() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, PATH);
    analyze(&library);
    library
        .intensity()
        .write(track, &curve_at(50.0), INTENSITY_VERSION - 1)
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

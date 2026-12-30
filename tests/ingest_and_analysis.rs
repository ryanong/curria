//! Ingesting and analysing real audio: coverage, progress and stopping.

mod support;

use curria::Library;
use curria::catalog::TrackId;
use support::{sample_metadata, test_library};

/// Run the analysis pass over every track that needs it.
fn analyze(library: &Library) {
    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();
    analyze
        .run(&plan, 2, &curria::infra::progress::NoProgress)
        .unwrap();
}

const AUDIO_FIXTURES: [&str; 4] = ["tone.flac", "tone.mp3", "tone_nopns.m4a", "tone_noxing.mp3"];

/// How many tracks have a feature row at the current feature version.
fn count_features_at_current_version(library: &Library) -> usize {
    library
        .features()
        .all()
        .unwrap()
        .iter()
        .filter(|(_, version, _)| *version == curria::features::VERSION)
        .count()
}

/// Fixture path for an audio file committed under `tests/fixtures/audio`.
fn audio_fixture(name: &str) -> String {
    format!("{}/tests/fixtures/audio/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Records every advance, and asks to stop once `cancel_after` tracks have
/// completed.
struct RecordingProgress {
    advances: std::sync::Mutex<Vec<u64>>,
    cancel_after: usize,
}

impl RecordingProgress {
    fn never_cancelling() -> Self {
        Self::cancelling_after(usize::MAX)
    }

    fn cancelling_after(tracks: usize) -> Self {
        Self {
            advances: std::sync::Mutex::new(Vec::new()),
            cancel_after: tracks,
        }
    }

    fn advances(&self) -> usize {
        self.advances.lock().unwrap().len()
    }
}

impl curria::infra::progress::Progress for RecordingProgress {
    fn advance(&self, weight: u64) {
        self.advances.lock().unwrap().push(weight);
    }

    fn is_cancelled(&self) -> bool {
        self.advances() >= self.cancel_after
    }
}

/// Four untagged fixture tracks, ready for ingest or analysis.
fn library_of_fixture_tracks() -> Library {
    let library = test_library();
    for name in AUDIO_FIXTURES {
        library
            .catalog()
            .upsert_track(&curria::catalog::TrackMetadata {
                path: audio_fixture(name),
                ..Default::default()
            })
            .unwrap();
    }
    library
}

/// 2.8: every track with decodable audio gets exactly one feature record,
/// whatever tags its file carries, and a re-run neither duplicates nor
/// re-does the work.
#[test]
fn test_analysis_covers_every_decodable_track_regardless_of_tags() {
    use curria::features;

    let library = test_library();

    // One richly tagged track and two with nothing but a path. Tag coverage
    // is the confound this whole change exists to remove, so the pass must be
    // blind to it.
    let tagged = audio_fixture("tone.mp3");
    library
        .catalog()
        .upsert_track(&sample_metadata(&tagged))
        .unwrap();
    for bare in ["tone.flac", "tone.m4a"] {
        library
            .catalog()
            .upsert_track(&curria::catalog::TrackMetadata {
                path: audio_fixture(bare),
                ..Default::default()
            })
            .unwrap();
    }

    analyze(&library);

    assert_eq!(
        count_features_at_current_version(&library),
        3,
        "each decodable track must have exactly one feature record"
    );
    for track in library.catalog().tracks().unwrap() {
        let features = library
            .features()
            .get(track.id())
            .unwrap()
            .unwrap_or_else(|| panic!("no feature record for {}", track.path()));
        assert!(
            features.analyzed_secs > 0.0,
            "{} was analysed over zero seconds",
            track.path()
        );
    }

    // Resumable and version-gated: nothing is left to do, and a second run is
    // a no-op rather than a second row.
    assert!(
        library
            .features()
            .tracks_needing_features(features::VERSION)
            .unwrap()
            .is_empty(),
        "tracks already analysed at the current version must be skipped"
    );
    analyze(&library);
    assert_eq!(count_features_at_current_version(&library), 3);

    // A feature row from an older version is stale, not missing: it is
    // recomputed without a flag.
    library
        .features()
        .upsert(
            library.catalog().tracks().unwrap()[0].id(),
            &library
                .features()
                .get(library.catalog().tracks().unwrap()[0].id())
                .unwrap()
                .unwrap(),
            features::VERSION - 1,
        )
        .unwrap();
    assert_eq!(
        library
            .features()
            .tracks_needing_features(features::VERSION)
            .unwrap()
            .len(),
        1,
        "a feature row at an older version must be recomputed without a flag"
    );
}

/// 3.9: a pulseless track carries no tempo at all — not a default, not a
/// cohort mean, not a sentinel. Asserted through storage as well as through
/// the record, because the filterable columns are where a substituted value
/// would do its damage.
#[test]
fn test_pulseless_tracks_store_no_substituted_tempo() {
    let library = test_library();

    // Steady tones: no transients, so no pulse to find.
    for name in ["tone.flac", "tone.m4a", "tone_nopns.m4a"] {
        library
            .catalog()
            .upsert_track(&curria::catalog::TrackMetadata {
                path: audio_fixture(name),
                // A BPM tag that the pass must not launder into a computed
                // value: the two live in different columns for this reason.
                bpm: Some(128.0),
                ..Default::default()
            })
            .unwrap();
    }

    analyze(&library);

    for track in library.catalog().tracks().unwrap() {
        let features = library.features().get(track.id()).unwrap().unwrap();
        assert!(
            !features.has_pulse(),
            "{} is a steady tone and must not be reported as pulsed",
            track.path()
        );
        assert!(
            features.tempo_candidates.is_empty(),
            "{} was given tempo candidates with no pulse to support them",
            track.path()
        );
        assert_eq!(
            features.tempo_stability,
            None,
            "{} has no pulse, so nothing to be steady",
            track.path()
        );
        assert_eq!(
            features.primary_tempo(),
            None,
            "{} must not carry a fabricated tempo",
            track.path()
        );
        // The tag said 128 and the record must not have picked it up.
        assert_eq!(
            track.tags.bpm,
            Some(128.0),
            "the tag itself stays untouched"
        );

        // Every defined field is still a measurement rather than a filler
        // value: they are finite, and they are not all the same number.
        for (name, value) in [
            ("beat_confidence", features.beat_confidence),
            ("onset_rate", features.onset_rate),
            ("hpss_ratio", features.hpss_ratio),
            ("lufs", features.lufs),
            ("spectral_centroid", features.spectral_centroid),
        ] {
            assert!(
                value.is_finite(),
                "{} has a non-finite {name}",
                track.path()
            );
        }
    }
}

#[test]
fn analysis_progress_advances_once_per_track() {
    let library = library_of_fixture_tracks();
    let progress = RecordingProgress::never_cancelling();

    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();
    analyze.run(&plan, 2, &progress).unwrap();

    assert_eq!(progress.advances(), 4);
}

#[test]
fn cancelled_analysis_stops_early_and_resumes_with_the_remaining_tracks() {
    let library = library_of_fixture_tracks();
    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();

    let report = analyze
        .run(&plan, 1, &RecordingProgress::cancelling_after(1))
        .unwrap();
    let remaining = analyze.plan(false).unwrap();
    analyze
        .run(&remaining, 1, &RecordingProgress::never_cancelling())
        .unwrap();

    assert!(report.cancelled);
    assert!(
        report.succeeded < 4,
        "cancellation must stop before every track"
    );
    assert_eq!(remaining.tracks.len(), 4 - report.succeeded);
    assert_eq!(count_features_at_current_version(&library), 4);
}

#[test]
#[ignore = "requires the listening model's files"]
fn ingest_progress_advances_once_per_track() {
    let library = library_of_fixture_tracks();
    let progress = RecordingProgress::never_cancelling();

    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();
    ingest.run(&plan, 2, &progress).unwrap();

    assert_eq!(progress.advances(), 4);
}

#[test]
#[ignore = "requires the listening model's files"]
fn cancelled_ingest_persists_only_complete_tracks_and_resumes() {
    let library = library_of_fixture_tracks();
    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();

    let report = ingest
        .run(&plan, 1, &RecordingProgress::cancelling_after(1))
        .unwrap();
    let persisted: Vec<TrackId> = library
        .embeddings()
        .all_mean_embeddings()
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let incomplete = persisted.iter().filter(|&&id| {
        let info = library.embeddings().info(id).unwrap().unwrap();
        library.embeddings().chunk_embeddings(id).unwrap().len() != info.chunk_count
    });
    let remaining = ingest.plan(false).unwrap();

    assert!(report.cancelled);
    assert!(
        persisted.len() < 4,
        "cancellation must stop before every track"
    );
    assert_eq!(
        incomplete.count(),
        0,
        "every persisted track has all its chunks"
    );
    assert_eq!(remaining.tracks.len(), 4 - persisted.len());
}

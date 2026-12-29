//! What training and classification need from each track and each stored
//! model: both embeddings and computed features, all current.

use candle_core::Device;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::muq::MUQ_EMBEDDING_DIM;
use curria::embedding::muq_repository::MuqEmbedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::{MUQ_VERSION, VERSION};
use curria::features::{self, AudioFeatures, TempoCandidate};
use curria::modeling::classifier::MultiLabelClassifier;
use curria::modeling::featurization::{EMBEDDING_BLOCK_DIM, FeatureStandardizer, RETAINED_GROUPS};
use curria::modeling::trained_model::TrainedModel;
use curria::{
    ClassifyOptions, ClassifyReport, Library, ModelError, NoProgress, TrainOptions, TrainingError,
};

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            ..Default::default()
        })
        .unwrap()
}

fn store_clap_at(library: &Library, track: TrackId, version: i64) {
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: vec![0.1; 512],
    };
    library
        .embeddings()
        .write(track, &TrackEmbedding::from_chunks(vec![chunk]), version)
        .unwrap();
}

fn store_muq_at(library: &Library, track: TrackId, version: i64) {
    let embedding = MuqEmbedding {
        vector: vec![0.03125; MUQ_EMBEDDING_DIM],
        window_count: 1,
    };
    library
        .muq_embeddings()
        .write(track, &embedding, version)
        .unwrap();
}

fn store_features_at(library: &Library, track: TrackId, version: i64) {
    let features = AudioFeatures {
        analyzed_secs: 300.0,
        tempo_candidates: vec![TempoCandidate {
            bpm: 120.0,
            strength: 1.0,
            octave_of_primary: Some(1),
        }],
        beat_confidence: 0.9,
        tempo_stability: Some(0.8),
        onset_rate: 2.0,
        hpss_ratio: 0.5,
        attack_sharpness: 0.0,
        decay_time: None,
        lufs: -20.0,
        crest_factor: 10.0,
        dynamic_range: 5.0,
        key_sequence: Vec::new(),
        key_confidence: 0.0,
        mode: None,
        modulation_count: 0,
        spectral_centroid: 1000.0,
        spectral_rolloff: 3000.0,
        spectral_flatness: 0.1,
        spectral_bandwidth: 1500.0,
        stereo_width: 0.0,
        low_end_energy: 0.2,
        timbre_jitter: 0.05,
    };
    library
        .features()
        .upsert(track, &features, version)
        .unwrap();
}

/// A track with everything the classifier reads.
fn complete_track(library: &Library, path: &str) -> TrackId {
    let track = add_track(library, path);
    store_clap_at(library, track, VERSION);
    store_muq_at(library, track, MUQ_VERSION);
    store_features_at(library, track, features::VERSION);
    track
}

// ── Training ────────────────────────────────────────────────────────────

fn training_error(library: &Library) -> TrainingError {
    library
        .train()
        .run(&TrainOptions::default(), &NoProgress)
        .err()
        .unwrap()
}

/// A labeled, complete track beside a labeled one left for the test to fill.
fn library_with_an_incomplete_labeled_track() -> (Library, TrackId) {
    let library = Library::in_memory().unwrap();
    let complete = complete_track(&library, "/music/complete.mp3");
    let incomplete = add_track(&library, "/music/incomplete.mp3");
    library.labels().seed(complete, "STILL").unwrap();
    library.labels().seed(incomplete, "STILL").unwrap();
    (library, incomplete)
}

fn is_missing_one_embedding(error: &TrainingError) -> bool {
    matches!(
        error,
        TrainingError::MissingEmbeddings { count: 1, example } if example == "/music/incomplete.mp3"
    )
}

#[test]
fn training_aborts_when_a_labeled_track_lacks_a_muq_embedding() {
    let (library, track) = library_with_an_incomplete_labeled_track();
    store_clap_at(&library, track, VERSION);
    store_features_at(&library, track, features::VERSION);

    let error = training_error(&library);

    assert!(is_missing_one_embedding(&error), "{error:?}");
    assert!(error.to_string().contains("listened to first"));
}

#[test]
fn training_aborts_when_a_labeled_track_lacks_a_clap_embedding() {
    let (library, track) = library_with_an_incomplete_labeled_track();
    store_muq_at(&library, track, MUQ_VERSION);
    store_features_at(&library, track, features::VERSION);

    let error = training_error(&library);

    assert!(is_missing_one_embedding(&error), "{error:?}");
}

#[test]
fn training_aborts_when_a_labeled_track_has_a_stale_embedding() {
    let (library, track) = library_with_an_incomplete_labeled_track();
    store_clap_at(&library, track, VERSION - 1);
    store_muq_at(&library, track, MUQ_VERSION);
    store_features_at(&library, track, features::VERSION);

    let error = training_error(&library);

    assert!(is_missing_one_embedding(&error), "{error:?}");
}

#[test]
fn training_aborts_when_a_labeled_track_has_stale_features() {
    let (library, track) = library_with_an_incomplete_labeled_track();
    store_clap_at(&library, track, VERSION);
    store_muq_at(&library, track, MUQ_VERSION);
    store_features_at(&library, track, features::VERSION - 1);

    let error = training_error(&library);

    assert!(
        matches!(error, TrainingError::MissingFeatures { count: 1, .. }),
        "{error:?}"
    );
    assert!(error.to_string().contains("analyzed first"));
}

#[test]
fn training_runs_before_any_track_has_an_intensity_curve() {
    let library = Library::in_memory().unwrap();
    let still = complete_track(&library, "/music/still.mp3");
    let flowing = complete_track(&library, "/music/flowing.mp3");
    library.labels().seed(still, "STILL").unwrap();
    library.labels().seed(flowing, "FLOWING").unwrap();

    let outcome = library.train().run(&TrainOptions::default(), &NoProgress);

    assert!(
        library
            .intensity()
            .for_tracks(&[still, flowing])
            .unwrap()
            .is_empty()
    );
    assert!(outcome.is_ok(), "{:?}", outcome.err());
}

// ── Classification ──────────────────────────────────────────────────────

/// A model in the current layout that gives every input a small weight.
fn save_model(library: &Library, labels: &[&str]) -> i64 {
    let standardizer = FeatureStandardizer::fit(RETAINED_GROUPS, &[]);
    let feature_dim = EMBEDDING_BLOCK_DIM + standardizer.dim();
    let weights = 0.01f32
        .to_le_bytes()
        .repeat((feature_dim + 1) * labels.len());
    let head =
        MultiLabelClassifier::from_weights(&weights, feature_dim, labels.len(), &Device::Cpu)
            .unwrap();
    let names = labels.iter().map(|l| l.to_string()).collect();
    library
        .models()
        .save(&TrainedModel::new(names, head, standardizer, None))
        .unwrap()
}

/// Store a one-label model of `width` inputs under the given layout.
fn store_old_model(library: &Library, width: usize, layout: Option<&str>) {
    library
        .db()
        .conn()
        .execute(
            "INSERT INTO models (label_map, weights, analyzer_version, feature_layout)
             VALUES ('[\"STILL\"]', zeroblob(?1), ?2, ?3)",
            rusqlite::params![(width as i64 + 1) * 4, VERSION, layout],
        )
        .unwrap();
}

fn classify(library: &Library) -> Result<ClassifyReport, ModelError> {
    let options = ClassifyOptions {
        threshold: Some(0.0),
        explain: true,
        disable_gate: true,
        ..Default::default()
    };
    library.classify().run(&options, &Device::Cpu)
}

#[test]
fn a_clap_only_model_is_refused_with_what_to_do_about_it() {
    let library = Library::in_memory().unwrap();
    let track = complete_track(&library, "/music/a.mp3");
    store_old_model(&library, 512, Some("embedding:512"));

    let error = classify(&library).unwrap_err();

    assert!(
        matches!(&error, ModelError::IncompatibleLayout { stored: Some(l), .. } if l == "embedding:512"),
        "{error:?}"
    );
    assert!(error.to_string().contains("trained again"), "{error}");
    assert!(library.scores().latest_for(track).unwrap().is_empty());
    assert!(library.labels().labels_for(track).unwrap().is_empty());
}

#[test]
fn a_model_with_no_recorded_layout_is_refused() {
    let library = Library::in_memory().unwrap();
    store_old_model(&library, 512, None);

    let error = classify(&library).unwrap_err();

    assert!(
        matches!(error, ModelError::IncompatibleLayout { stored: None, .. }),
        "{error:?}"
    );
}

#[test]
fn a_model_trained_on_an_older_muq_version_is_refused() {
    let library = Library::in_memory().unwrap();
    let model = save_model(&library, &["STILL"]);
    library
        .db()
        .conn()
        .execute(
            "UPDATE models SET feature_layout = replace(feature_layout, ?1, '@v0') WHERE id = ?2",
            rusqlite::params![format!("@v{MUQ_VERSION}"), model],
        )
        .unwrap();

    let error = classify(&library).unwrap_err();

    assert!(
        matches!(error, ModelError::IncompatibleLayout { .. }),
        "{error:?}"
    );
}

#[test]
fn classify_skips_and_counts_tracks_missing_an_input() {
    let library = Library::in_memory().unwrap();
    let complete = complete_track(&library, "/music/complete.mp3");
    let clap_only = add_track(&library, "/music/clap-only.mp3");
    store_clap_at(&library, clap_only, VERSION);
    store_features_at(&library, clap_only, features::VERSION);
    let muq_only = add_track(&library, "/music/muq-only.mp3");
    store_muq_at(&library, muq_only, MUQ_VERSION);
    let unanalysed = add_track(&library, "/music/unanalysed.mp3");
    store_clap_at(&library, unanalysed, VERSION);
    store_muq_at(&library, unanalysed, MUQ_VERSION);
    save_model(&library, &["STILL"]);

    let report = classify(&library).unwrap();

    let classified: Vec<TrackId> = report.classified.iter().map(|t| t.track_id).collect();
    assert_eq!(classified, vec![complete]);
    assert_eq!((report.missing_embeddings, report.missing_features), (2, 1));
    assert!(library.scores().latest_for(clap_only).unwrap().is_empty());
}

#[test]
fn an_explanation_adds_up_to_the_labels_logit() {
    let library = Library::in_memory().unwrap();
    complete_track(&library, "/music/a.mp3");
    save_model(&library, &["FLOWING", "STILL"]);

    let report = classify(&library).unwrap();

    let predictions = &report.classified[0].stored;
    assert_eq!(predictions.len(), 2);
    for prediction in predictions {
        let why = prediction.attribution.as_ref().unwrap();
        let logit = (prediction.confidence / (1.0 - prediction.confidence)).ln();
        let total = why.clap + why.muq + why.computed + why.bias;
        assert!((total - logit).abs() < 1e-3, "{total} against {logit}");
        assert_ne!(why.clap, 0.0);
        assert_ne!(why.muq, 0.0);
    }
}

#[test]
fn a_tempo_the_user_set_leaves_the_classifiers_inputs_as_they_were() {
    let library = Library::in_memory().unwrap();
    let track = complete_track(&library, "/music/a.mp3");
    save_model(&library, &["FLOWING", "STILL"]);
    classify(&library).unwrap();
    let before = library.scores().latest_for(track).unwrap();

    library.choose_tempo().set(track, 60).unwrap();
    classify(&library).unwrap();

    let after = library.scores().latest_for(track).unwrap();
    assert_eq!(after["STILL"].score, before["STILL"].score);
    assert_eq!(after["FLOWING"].score, before["FLOWING"].score);
}

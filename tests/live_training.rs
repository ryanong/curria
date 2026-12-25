//! Updating the model from the user's ratings: quick checks, the models they
//! replace, and the suggestions that follow.

use std::sync::Mutex;

use candle_core::Device;
use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::embedding::muq::MUQ_EMBEDDING_DIM;
use curria::embedding::muq_repository::MuqEmbedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::{MUQ_VERSION, VERSION};
use curria::features::{self, AudioFeatures};
use curria::{
    Check, ClassifyOptions, Library, NoProgress, Progress, ReadinessAssessment, TrainOptions,
    TrainingError,
};

/// Which of two clearly different sounds a song has.
#[derive(Clone, Copy)]
enum Sound {
    Calm,
    Driving,
}

fn add_song(library: &Library, name: &str, sound: Sound) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        title: Some(name.to_string()),
        ..Default::default()
    };
    let track = library.catalog().upsert_track(&metadata).unwrap();

    let mut clap = vec![0.0; 512];
    clap[sound as usize] = 1.0;
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: clap,
    };
    library
        .embeddings()
        .write(track, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
        .unwrap();
    let muq = MuqEmbedding {
        vector: vec![0.03125; MUQ_EMBEDDING_DIM],
        window_count: 1,
    };
    library
        .muq_embeddings()
        .write(track, &muq, MUQ_VERSION)
        .unwrap();
    library
        .features()
        .upsert(track, &silent_features(), features::VERSION)
        .unwrap();
    track
}

fn silent_features() -> AudioFeatures {
    AudioFeatures {
        analyzed_secs: 300.0,
        tempo_candidates: Vec::new(),
        beat_confidence: 0.0,
        tempo_stability: None,
        onset_rate: 0.0,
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
    }
}

/// Twenty calm songs tagged STILL and twenty driving ones tagged FLOWING.
fn tagged_library() -> Library {
    let library = Library::in_memory().unwrap();
    tag_songs(&library);
    library
}

fn tag_songs(library: &Library) {
    for i in 0..20 {
        let still = add_song(library, &format!("calm {i}"), Sound::Calm);
        let flowing = add_song(library, &format!("driving {i}"), Sound::Driving);
        library.catalog().seed(still, "STILL").unwrap();
        library.catalog().seed(flowing, "FLOWING").unwrap();
    }
}

fn update(library: &Library) -> i64 {
    library
        .update_model()
        .run(Check::Quick, &NoProgress)
        .unwrap()
        .trained
        .model_id
}

/// A full check, with few epochs since how well it fits does not matter.
fn train_fully(library: &Library) -> i64 {
    let options = TrainOptions {
        epochs: 2,
        ..TrainOptions::default()
    };
    let model = library.train().run(&options, &NoProgress).unwrap().model_id;
    library
        .classify()
        .run(&ClassifyOptions::default(), &Device::Cpu)
        .unwrap();
    model
}

fn model_ids(library: &Library, table: &str, column: &str) -> Vec<i64> {
    let sql = format!("SELECT DISTINCT {column} FROM {table} ORDER BY 1");
    let mut stmt = library.db().conn().prepare(&sql).unwrap();
    let ids = stmt.query_map([], |row| row.get(0)).unwrap();
    ids.collect::<Result<_, _>>().unwrap()
}

fn label_on(library: &Library, track: TrackId, name: &str) -> Option<Option<u8>> {
    let labels = library.catalog().labels_for(track).unwrap();
    labels
        .iter()
        .find(|label| label.name == name)
        .map(|label| label.fit.map(Fit::value))
}

/// Counts the models a run fits, from the note each fit starts with.
#[derive(Default)]
struct FitCounter(Mutex<usize>);

impl Progress for FitCounter {
    fn note(&self, message: &str) {
        if message.starts_with("Training classifier") {
            *self.0.lock().unwrap() += 1;
        }
    }
}

/// Asks to stop once the last model is fitted, as a late rating would.
#[derive(Default)]
struct CancelAfterFitting(FitCounter);

impl Progress for CancelAfterFitting {
    fn note(&self, message: &str) {
        self.0.note(message);
        if message.contains("Epoch 500/500") && *self.0.0.lock().unwrap() == 2 {
            *self.0.0.lock().unwrap() = usize::MAX;
        }
    }

    fn is_cancelled(&self) -> bool {
        *self.0.0.lock().unwrap() == usize::MAX
    }
}

#[test]
fn a_quick_check_fits_two_models_and_stores_verdicts_without_curves() {
    let library = tagged_library();
    let fits = FitCounter::default();

    let report = library.update_model().run(Check::Quick, &fits).unwrap();

    assert_eq!(*fits.0.lock().unwrap(), 2);
    let verdicts = library.models().readiness(report.trained.model_id).unwrap();
    assert_eq!(
        verdicts
            .iter()
            .map(|v| v.label.as_str())
            .collect::<Vec<_>>(),
        ["FLOWING", "STILL"]
    );
    assert!(verdicts.iter().all(|v| v.trend.is_none()));
    assert!(library.models().latest_curve_findings().unwrap().is_empty());
}

#[test]
fn a_quick_update_replaces_only_the_previous_quick_model() {
    let library = tagged_library();
    let full = train_fully(&library);
    update(&library);

    let latest = update(&library);

    assert_eq!(model_ids(&library, "models", "id"), [full, latest]);
    assert_eq!(
        model_ids(&library, "label_scores", "model_id"),
        [full, latest]
    );
    assert_eq!(
        model_ids(&library, "label_readiness", "model_id"),
        [full, latest]
    );
}

#[test]
fn a_quick_verdict_is_reported_with_the_last_full_checks_findings() {
    let library = tagged_library();
    train_fully(&library);
    let measured = library.models().latest_curve_findings().unwrap();

    update(&library);

    let ReadinessAssessment::Measured {
        verdicts,
        curve_findings,
        ..
    } = library.assess_readiness().run().unwrap()
    else {
        panic!("expected verdicts")
    };
    assert!(verdicts.iter().all(|v| v.trend.is_none()));
    assert!(curve_findings.contains_key("STILL"));
    assert_eq!(curve_findings, measured);
}

#[test]
fn an_update_withdraws_a_stale_suggestion_and_adds_the_one_that_fits() {
    let library = tagged_library();
    let driving = add_song(&library, "new", Sound::Driving);
    library.catalog().suggest(driving, "STILL").unwrap();

    update(&library);

    assert_eq!(label_on(&library, driving, "STILL"), None);
    assert_eq!(label_on(&library, driving, "FLOWING"), Some(None));
}

#[test]
fn an_update_never_changes_a_rating() {
    let library = tagged_library();
    let driving = add_song(&library, "new", Sound::Driving);
    library
        .catalog()
        .assign(driving, "STILL", Fit::new(3).unwrap())
        .unwrap();

    update(&library);

    assert_eq!(label_on(&library, driving, "STILL"), Some(Some(3)));
}

#[test]
fn a_cancelled_update_keeps_the_previous_model_and_its_suggestions() {
    let library = tagged_library();
    let driving = add_song(&library, "new", Sound::Driving);
    let previous = update(&library);
    library
        .catalog()
        .assign(driving, "STILL", Fit::new(5).unwrap())
        .unwrap();

    let error = library
        .update_model()
        .run(Check::Quick, &CancelAfterFitting::default())
        .err()
        .unwrap();

    assert!(matches!(error, TrainingError::Cancelled), "{error:?}");
    assert_eq!(library.models().latest_id().unwrap(), Some(previous));
    assert_eq!(model_ids(&library, "label_scores", "model_id"), [previous]);
    assert_eq!(label_on(&library, driving, "FLOWING"), Some(None));
    assert_eq!(label_on(&library, driving, "STILL"), Some(Some(5)));
}

#[test]
fn a_full_check_is_stale_once_a_rating_is_newer() {
    let library = tagged_library();
    train_fully(&library);
    let fresh = library.assess_readiness().full_check_is_stale().unwrap();

    library
        .db()
        .conn()
        .execute(
            "UPDATE models SET trained_as_of = '2026-01-01 00:00:00'",
            [],
        )
        .unwrap();

    assert!(!fresh);
    assert!(library.assess_readiness().full_check_is_stale().unwrap());
}

#[test]
fn a_readiness_bar_changed_in_the_config_file_applies_to_the_next_update() {
    let dir = std::env::temp_dir().join(format!("curria-bar-{}", uuid::Uuid::new_v4()));
    let paths = curria::Paths {
        db: dir.join("library.db"),
        config: dir.join("config.toml"),
    };
    let library = Library::open(&paths).unwrap();
    tag_songs(&library);

    std::fs::write(&paths.config, "[readiness]\nmin_examples = 10\n").unwrap();
    let model = update(&library);

    let verdicts = library.models().readiness(model).unwrap();
    assert!(
        verdicts
            .iter()
            .all(|v| !v.failed_criteria.iter().any(|c| c.starts_with("examples")))
    );
}

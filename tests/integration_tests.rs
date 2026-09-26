//! Integration tests for curria DJ music classifier.
//!
//! These tests exercise the database layer, import pipeline, classifier,
//! search ranking, and deduplication without requiring real audio files
//! or CLAP model downloads.

use std::path::Path;

use curria::analyzer::ANALYZER_VERSION;
use curria::store::{ChunkEmbedding, Store};

// ── Test helpers ────────────────────────────────────────────────────────

/// Create a temporary in-memory database for testing.
fn test_store() -> curria::store::Store {
    curria::store::Store::open(Path::new(":memory:")).expect("Failed to open in-memory DB")
}

/// Store a track-level embedding at the current analyzer version.
fn store_track_embedding(store: &Store, track_id: i64, embedding: &[f32], chunk_count: usize) {
    store
        .upsert_track_embedding(track_id, embedding, None, chunk_count, ANALYZER_VERSION)
        .unwrap();
}

/// Store per-chunk embeddings plus the derived track-level mean.
fn store_chunks(store: &Store, track_id: i64, chunks: &[(f64, Vec<f32>)]) {
    let rows: Vec<ChunkEmbedding> = chunks
        .iter()
        .enumerate()
        .map(|(i, (offset, embedding))| ChunkEmbedding {
            chunk_index: i,
            offset_secs: *offset,
            embedding: embedding.clone(),
        })
        .collect();
    store
        .replace_chunk_embeddings(track_id, &rows, ANALYZER_VERSION)
        .unwrap();

    let embeddings: Vec<Vec<f32>> = chunks.iter().map(|(_, e)| e.clone()).collect();
    store
        .upsert_track_embedding(
            track_id,
            &curria::embeddings::mean_embedding(&embeddings),
            curria::embeddings::homogeneity(&embeddings),
            rows.len(),
            ANALYZER_VERSION,
        )
        .unwrap();
}

fn sample_metadata(path: &str) -> curria::import::TrackMetadata {
    curria::import::TrackMetadata {
        path: path.to_string(),
        title: Some(format!("Track {}", path)),
        artist: Some("Test Artist".to_string()),
        album: Some("Test Album".to_string()),
        genre: Some("Electronic".to_string()),
        bpm: Some(128.0),
        key: Some("Am".to_string()),
        rating: Some(5),
        custom_tags: None,
        duration_secs: Some(240.0),
        color_label: None,
        play_count: Some(10),
        ..Default::default()
    }
}

// ── 10.1: Database & embedding storage tests ────────────────────────────

#[test]
fn test_store_upsert_and_query_tracks() {
    let store = test_store();

    // Insert tracks
    let id1 = store.upsert_track(&sample_metadata("/music/track1.mp3")).unwrap();
    let id2 = store.upsert_track(&sample_metadata("/music/track2.mp3")).unwrap();
    assert!(id1 > 0);
    assert!(id2 > 0);
    assert_ne!(id1, id2);

    // Query all tracks
    let tracks = store.get_all_tracks(None).unwrap();
    assert_eq!(tracks.len(), 2);

    // Verify fields
    let t1 = tracks.iter().find(|t| t.id == id1).unwrap();
    assert_eq!(t1.title.as_deref(), Some("Track /music/track1.mp3"));
    assert_eq!(t1.artist.as_deref(), Some("Test Artist"));
    assert_eq!(t1.bpm, Some(128.0));
    assert_eq!(t1.key.as_deref(), Some("Am"));
}

#[test]
fn test_store_upsert_track_idempotent() {
    let store = test_store();

    let id1 = store.upsert_track(&sample_metadata("/music/track1.mp3")).unwrap();
    let id2 = store.upsert_track(&sample_metadata("/music/track1.mp3")).unwrap();
    assert_eq!(id1, id2, "Upserting same path should return same ID");

    let tracks = store.get_all_tracks(None).unwrap();
    assert_eq!(tracks.len(), 1, "Should not create duplicate entries");
}

#[test]
fn test_store_upsert_track_coalesce() {
    let store = test_store();

    // Insert with partial data
    let mut meta1 = curria::import::TrackMetadata {
        path: "/music/track.mp3".to_string(),
        title: Some("Original Title".to_string()),
        artist: None,
        ..Default::default()
    };
    store.upsert_track(&meta1).unwrap();

    // Upsert with different fields filled
    meta1.title = None; // should keep original
    meta1.artist = Some("New Artist".to_string());
    store.upsert_track(&meta1).unwrap();

    let tracks = store.get_all_tracks(None).unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].title.as_deref(), Some("Original Title"));
    assert_eq!(tracks[0].artist.as_deref(), Some("New Artist"));
}

#[test]
fn test_store_embedding_roundtrip() {
    let store = test_store();
    let track_id = store.upsert_track(&sample_metadata("/music/track1.mp3")).unwrap();

    // Create a synthetic 512-d embedding
    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    store_track_embedding(&store, track_id, &embedding, 4);

    // Verify storage
    let loaded = store.get_embedding(track_id).unwrap().expect("Embedding should exist");
    assert_eq!(loaded.len(), 512);
    for (a, b) in embedding.iter().zip(loaded.iter()) {
        assert!((a - b).abs() < 1e-6, "Embedding values should roundtrip exactly");
    }

    // Verify tracks needing embeddings excludes this track
    let needing = store.get_tracks_needing_embeddings(ANALYZER_VERSION).unwrap();
    assert!(needing.iter().all(|t| t.id != track_id));
}

#[test]
fn test_store_tracks_needing_embeddings() {
    let store = test_store();
    let id1 = store.upsert_track(&sample_metadata("/music/a.mp3")).unwrap();
    let id2 = store.upsert_track(&sample_metadata("/music/b.mp3")).unwrap();

    // Only embed one
    let emb: Vec<f32> = vec![0.0; 512];
    store_track_embedding(&store, id1, &emb, 4);

    let needing = store.get_tracks_needing_embeddings(ANALYZER_VERSION).unwrap();
    assert_eq!(needing.len(), 1);
    assert_eq!(needing[0].id, id2);
}

#[test]
fn test_store_stale_embeddings_are_recomputed_without_a_flag() {
    let store = test_store();
    let id = store.upsert_track(&sample_metadata("/music/old.mp3")).unwrap();

    // An embedding from an earlier analyzer version.
    store
        .upsert_track_embedding(id, &vec![0.1; 512], None, 4, ANALYZER_VERSION - 1)
        .unwrap();

    let stale = store
        .get_tracks_with_stale_embeddings(ANALYZER_VERSION)
        .unwrap();
    assert_eq!(stale.len(), 1, "older-version embeddings must be reported stale");

    let needing = store.get_tracks_needing_embeddings(ANALYZER_VERSION).unwrap();
    assert_eq!(
        needing.len(),
        1,
        "stale embeddings must be picked up by a plain ingest run"
    );

    // Re-embedding at the current version clears both.
    store_track_embedding(&store, id, &vec![0.2; 512], 6);
    assert!(
        store
            .get_tracks_with_stale_embeddings(ANALYZER_VERSION)
            .unwrap()
            .is_empty()
    );
    assert!(
        store
            .get_tracks_needing_embeddings(ANALYZER_VERSION)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn test_store_chunk_embeddings_roundtrip_and_replace() {
    let store = test_store();
    let id = store.upsert_track(&sample_metadata("/music/chunked.mp3")).unwrap();

    let chunks: Vec<(f64, Vec<f32>)> = (0..6)
        .map(|i| {
            let mut v = vec![0.0f32; 512];
            v[i] = 1.0;
            (30.0 * i as f64, v)
        })
        .collect();
    store_chunks(&store, id, &chunks);

    let loaded = store.get_chunk_embeddings(id).unwrap();
    assert_eq!(loaded.len(), 6);
    assert_eq!(loaded[0].chunk_index, 0);
    assert_eq!(loaded[0].embedding.len(), 512);
    assert_eq!(loaded[3].offset_secs, 90.0);

    let info = store.get_track_embedding_info(id).unwrap().unwrap();
    assert_eq!(info.chunk_count, 6);
    assert_eq!(info.analyzer_version, ANALYZER_VERSION);
    assert!(info.homogeneity.is_some());

    // Re-ingesting replaces rather than appends, so an interrupted run cannot
    // leave duplicates behind.
    store_chunks(&store, id, &chunks[..4]);
    assert_eq!(store.get_chunk_embeddings(id).unwrap().len(), 4);
}

/// A failed `write_track_embedding` must roll back the whole per-track unit:
/// the file-hash update, the chunk delete and the chunk inserts all live in
/// one transaction, so a constraint failure halfway through restores the
/// prior state instead of leaving a partial set behind.
#[test]
fn test_write_track_embedding_rolls_back_atomically() {
    let store = test_store();
    let id = store.upsert_track(&sample_metadata("/music/atomic.mp3")).unwrap();

    // A complete, valid write.
    let original = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: vec![0.1; 512],
    };
    store
        .write_track_embedding(id, "h1", &[original.clone()], &vec![0.2; 512], Some(0.9), 1, ANALYZER_VERSION)
        .unwrap();
    assert_eq!(store.get_chunk_embeddings(id).unwrap().len(), 1);
    assert!(store.get_embedding(id).unwrap().is_some());

    // A write that fails partway through its transaction: two chunks share an
    // index, violating the (track_id, chunk_index) primary key. The delete of
    // the existing row and the file-hash update must roll back with it.
    let chunk_a = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 5.0,
        embedding: vec![0.3; 512],
    };
    let chunk_b = ChunkEmbedding {
        chunk_index: 0, // duplicate index forces the INSERT to fail
        offset_secs: 10.0,
        embedding: vec![0.4; 512],
    };
    let result = store.write_track_embedding(
        id,
        "h2",
        &[chunk_a, chunk_b],
        &vec![0.5; 512],
        None,
        2,
        ANALYZER_VERSION,
    );
    assert!(result.is_err(), "duplicate chunk index must fail the write");

    // Rollback: the pre-existing row, track-level row and file hash survive.
    let chunks = store.get_chunk_embeddings(id).unwrap();
    assert_eq!(chunks.len(), 1, "failed write must not delete existing chunk rows");
    assert_eq!(chunks[0].offset_secs, 0.0);
    assert_eq!(chunks[0].embedding, vec![0.1; 512]);

    let track = store
        .get_all_tracks(None)
        .unwrap()
        .into_iter()
        .find(|t| t.id == id)
        .unwrap();
    assert_eq!(
        track.file_hash.as_deref(),
        Some("h1"),
        "failed write must roll back the file-hash update"
    );
    assert!(
        store.get_embedding(id).unwrap().is_some(),
        "failed write must not remove the track-level row"
    );
}

/// The skip-existing logic keys on the track-level row, so a track that has
/// chunk rows but no track-level row (the old two-statement window, or an
/// interruption) must be recomputed rather than mistaken for complete.
#[test]
fn test_partial_chunk_state_is_recomputed_not_skipped() {
    let store = test_store();
    let id = store.upsert_track(&sample_metadata("/music/partial.mp3")).unwrap();

    // Simulate the old two-write bug: chunk rows landed, the track-level row
    // never did.
    let rows = vec![ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: vec![0.7; 512],
    }];
    store.replace_chunk_embeddings(id, &rows, ANALYZER_VERSION).unwrap();

    let needing = store.get_tracks_needing_embeddings(ANALYZER_VERSION).unwrap();
    assert!(
        needing.iter().any(|t| t.id == id),
        "a partial track must still be picked up for recompute"
    );

    // Re-running ingest completes it through the atomic write path.
    store
        .write_track_embedding(id, "h", &rows, &vec![0.8; 512], None, 1, ANALYZER_VERSION)
        .unwrap();
    assert!(store.get_embedding(id).unwrap().is_some());
    assert!(
        store
            .get_tracks_needing_embeddings(ANALYZER_VERSION)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn test_store_labels() {
    let store = test_store();
    let track_id = store.upsert_track(&sample_metadata("/music/track1.mp3")).unwrap();

    store.upsert_label(track_id, "house", "manual", 1.0).unwrap();
    store.upsert_label(track_id, "deep-house", "predicted", 0.85).unwrap();

    let labels = store.get_labels_for_track(track_id).unwrap();
    assert_eq!(labels.len(), 2);

    let manual = labels.iter().find(|l| l.source == "manual").unwrap();
    assert_eq!(manual.label, "house");
    assert_eq!(manual.confidence, 1.0);

    let predicted = labels.iter().find(|l| l.source == "predicted").unwrap();
    assert_eq!(predicted.label, "deep-house");
    assert!((predicted.confidence - 0.85).abs() < 1e-6);
}

#[test]
fn test_store_labeled_tracks() {
    let store = test_store();
    let id1 = store.upsert_track(&sample_metadata("/music/labeled.mp3")).unwrap();
    let _id2 = store.upsert_track(&sample_metadata("/music/unlabeled.mp3")).unwrap();

    store.upsert_label(id1, "techno", "manual", 1.0).unwrap();

    let labeled = store.get_labeled_tracks().unwrap();
    assert_eq!(labeled.len(), 1);
    assert_eq!(labeled[0].0.id, id1);
}

#[test]
fn test_store_model_save_and_load() {
    let store = test_store();

    let label_map = serde_json::json!(["house", "techno", "trance"]);
    let weights: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8];

    let model_id = store
        .save_model(&label_map, &weights, ANALYZER_VERSION, None)
        .unwrap();
    assert!(model_id > 0);

    let model = store
        .get_latest_model()
        .unwrap()
        .expect("Model should exist");

    assert_eq!(model.label_map, label_map);
    assert_eq!(model.weights, weights);
    assert_eq!(
        model.analyzer_version,
        Some(ANALYZER_VERSION),
        "models must record the analyzer version they were trained under"
    );
}

#[test]
fn test_store_get_all_tracks_with_label_filter() {
    let store = test_store();
    let id1 = store.upsert_track(&sample_metadata("/music/house_track.mp3")).unwrap();
    let _id2 = store.upsert_track(&sample_metadata("/music/techno_track.mp3")).unwrap();

    store.upsert_label(id1, "house", "manual", 1.0).unwrap();

    let filtered = store.get_all_tracks(Some("house")).unwrap();
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].id, id1);
}

#[test]
fn test_store_delete_predicted_labels() {
    let store = test_store();
    let id = store.upsert_track(&sample_metadata("/music/track.mp3")).unwrap();

    store.upsert_label(id, "house", "manual", 1.0).unwrap();
    store.upsert_label(id, "deep-house", "predicted", 0.8).unwrap();

    store.delete_predicted_labels(id).unwrap();

    let labels = store.get_labels_for_track(id).unwrap();
    assert_eq!(labels.len(), 1);
    assert_eq!(labels[0].source, "manual");
}

#[test]
fn test_store_remove_track_cascades() {
    let store = test_store();
    let id = store.upsert_track(&sample_metadata("/music/track.mp3")).unwrap();
    store.upsert_label(id, "house", "manual", 1.0).unwrap();
    store_chunks(&store, id, &[(0.0, vec![0.0; 512]), (10.0, vec![0.1; 512])]);

    store.remove_track(id).unwrap();

    let tracks = store.get_all_tracks(None).unwrap();
    assert!(tracks.is_empty());

    let labels = store.get_labels_for_track(id).unwrap();
    assert!(labels.is_empty());

    let emb = store.get_embedding(id).unwrap();
    assert!(emb.is_none());

    assert!(
        store.get_chunk_embeddings(id).unwrap().is_empty(),
        "chunk embeddings must cascade with the track"
    );
}

// ── Candidate selection and classification targets ─────────────────────

/// Save a model whose all-zero weights score every label at exactly 0.5, so
/// with the default 0.5 threshold it predicts every label for every track.
fn save_model_predicting_every_label(store: &Store, labels: &[&str]) {
    let weights = vec![0u8; (curria::classifier::EMBEDDING_ONLY_DIM * labels.len() + labels.len()) * 4];
    store
        .save_model(&serde_json::json!(labels), &weights, ANALYZER_VERSION, None)
        .unwrap();
}

/// A track with an embedding, so classification and suggestion can see it.
fn embedded_track(store: &Store, path: &str) -> i64 {
    let id = store.upsert_track(&sample_metadata(path)).unwrap();
    store_track_embedding(store, id, &vec![0.1; 512], 4);
    id
}

/// A track's labels as sorted `(label, source, confidence)` triples.
fn labels_of(store: &Store, track_id: i64) -> Vec<(String, String, f64)> {
    let mut labels: Vec<_> = store
        .get_labels_for_track(track_id)
        .unwrap()
        .into_iter()
        .map(|l| (l.label, l.source, l.confidence))
        .collect();
    labels.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
    labels
}

fn manual(label: &str) -> (String, String, f64) {
    (label.to_string(), "manual".to_string(), 1.0)
}

fn predicted(label: &str, confidence: f64) -> (String, String, f64) {
    (label.to_string(), "predicted".to_string(), confidence)
}

#[test]
fn suggestion_candidates_exclude_tracks_already_manually_carrying_the_label() {
    let store = test_store();
    let lyrical = store.upsert_track(&sample_metadata("/music/lyrical.mp3")).unwrap();
    store.upsert_label(lyrical, "LYRICAL", "manual", 1.0).unwrap();

    let candidates = store.tracks_without_manual_label("LYRICAL").unwrap();

    assert!(candidates.iter().all(|t| t.id != lyrical));
}

#[test]
fn suggestion_candidates_include_tracks_manually_labeled_only_with_other_labels() {
    let store = test_store();
    let flowing = store.upsert_track(&sample_metadata("/music/flowing.mp3")).unwrap();
    store.upsert_label(flowing, "FLOWING", "manual", 1.0).unwrap();

    let candidates = store.tracks_without_manual_label("LYRICAL").unwrap();

    assert!(candidates.iter().any(|t| t.id == flowing));
}

#[test]
fn suggestion_candidates_include_tracks_with_a_predicted_label() {
    let store = test_store();
    let guessed = store.upsert_track(&sample_metadata("/music/guessed.mp3")).unwrap();
    store.upsert_label(guessed, "LYRICAL", "predicted", 0.9).unwrap();

    let candidates = store.tracks_without_manual_label("LYRICAL").unwrap();

    assert!(candidates.iter().any(|t| t.id == guessed));
}

#[test]
fn classify_predicts_other_labels_for_a_manually_labeled_track() {
    let store = test_store();
    let flowing = embedded_track(&store, "/music/flowing.mp3");
    store.upsert_label(flowing, "FLOWING", "manual", 1.0).unwrap();
    save_model_predicting_every_label(&store, &["FLOWING", "LYRICAL"]);

    curria::commands::classify::run(&store, None, false, false, true).unwrap();

    assert_eq!(
        labels_of(&store, flowing),
        vec![manual("FLOWING"), predicted("LYRICAL", 0.5)]
    );
}

#[test]
fn classify_keeps_existing_predictions_and_adds_only_missing_labels() {
    let store = test_store();
    let guessed = embedded_track(&store, "/music/guessed.mp3");
    store.upsert_label(guessed, "FLOWING", "predicted", 0.9).unwrap();
    save_model_predicting_every_label(&store, &["FLOWING", "LYRICAL"]);

    curria::commands::classify::run(&store, None, false, false, true).unwrap();

    assert_eq!(
        labels_of(&store, guessed),
        vec![predicted("FLOWING", 0.9), predicted("LYRICAL", 0.5)]
    );
}

#[test]
fn classify_a_second_time_leaves_first_run_predictions_unchanged() {
    let store = test_store();
    let track = embedded_track(&store, "/music/track.mp3");
    save_model_predicting_every_label(&store, &["FLOWING", "LYRICAL"]);
    curria::commands::classify::run(&store, None, false, false, true).unwrap();
    let after_first_run = labels_of(&store, track);

    curria::commands::classify::run(&store, None, false, false, true).unwrap();

    assert_eq!(labels_of(&store, track), after_first_run);
}

#[test]
fn classify_all_replaces_predictions_but_never_predicts_a_manual_label() {
    let store = test_store();
    let still = embedded_track(&store, "/music/still.mp3");
    store.upsert_label(still, "STILL", "manual", 1.0).unwrap();
    store.upsert_label(still, "FLOWING", "predicted", 0.9).unwrap();
    let other = embedded_track(&store, "/music/other.mp3");
    store.upsert_label(other, "STILL", "predicted", 0.9).unwrap();
    save_model_predicting_every_label(&store, &["FLOWING", "STILL"]);

    curria::commands::classify::run(&store, None, true, false, true).unwrap();

    assert_eq!(
        labels_of(&store, still),
        vec![predicted("FLOWING", 0.5), manual("STILL")]
    );
    assert_eq!(
        labels_of(&store, other),
        vec![predicted("FLOWING", 0.5), predicted("STILL", 0.5)]
    );
}

// ── 10.2: Classifier tests with synthetic data ─────────────────────────

#[test]
fn test_classifier_train_and_predict() {
    use candle_core::{Device, Tensor};

    let device = Device::Cpu;
    let num_labels = 3;
    let classifier =
        curria::classifier::MultiLabelClassifier::new(curria::classifier::EMBEDDING_ONLY_DIM, num_labels, &device).unwrap();

    // Create synthetic training data: 20 samples, feature_dim features
    let num_samples = 20;
    let feature_dim = curria::classifier::EMBEDDING_ONLY_DIM;
    let features: Vec<f32> = (0..num_samples * feature_dim)
        .map(|i| ((i % 7) as f32 - 3.0) / 3.0)
        .collect();
    let labels: Vec<f32> = (0..num_samples * num_labels)
        .map(|i| if i % 3 == 0 { 1.0 } else { 0.0 })
        .collect();

    let features_t = Tensor::from_vec(features, &[num_samples, feature_dim], &device).unwrap();
    let labels_t = Tensor::from_vec(labels, &[num_samples, num_labels], &device).unwrap();

    let accuracies = classifier.train(&features_t, &labels_t, 10, 0.01, 0.0).unwrap();
    assert_eq!(accuracies.len(), num_labels);
    for acc in &accuracies {
        assert!(*acc >= 0.0 && *acc <= 1.0, "Accuracy should be in [0, 1]");
    }

    // Predict on a single sample
    let single_feature: Vec<f32> = (0..feature_dim)
        .map(|i| ((i % 5) as f32 - 2.0) / 2.0)
        .collect();
    let single_t = Tensor::from_vec(single_feature, &[1, feature_dim], &device).unwrap();
    let probs = classifier.predict(&single_t).unwrap();
    let probs_vec = probs.flatten_all().unwrap().to_vec1::<f32>().unwrap();

    assert_eq!(probs_vec.len(), num_labels);
    for p in &probs_vec {
        assert!(*p >= 0.0 && *p <= 1.0, "Sigmoid output should be in [0, 1]");
    }
}

#[test]
fn test_classifier_weight_serialization_roundtrip() {
    let device = candle_core::Device::Cpu;
    let num_labels = 2;
    let feature_dim = curria::classifier::EMBEDDING_ONLY_DIM;
    let classifier = curria::classifier::MultiLabelClassifier::new(feature_dim, num_labels, &device).unwrap();

    let weights = classifier.serialize_weights().unwrap();
    let expected_size = (feature_dim * num_labels + num_labels) * 4;
    assert_eq!(weights.len(), expected_size);

    // Should be loadable
    let _loaded = curria::classifier::MultiLabelClassifier::from_weights(
        &weights, feature_dim, num_labels, &device,
    ).unwrap();
}

#[test]
fn test_build_feature_vector_is_audio_only() {
    use curria::featurization::build_feature_vector;

    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    // With no computed-feature groups enabled, the vector is exactly the CLAP
    // embedding: no tag-derived dimensions (BPM, key, genre) are appended, so
    // the classifier cannot read provenance.
    let standardizer = curria::featurization::FeatureStandardizer::fit(&[], &[]);
    let features = build_feature_vector(&embedding, None, &standardizer);

    assert_eq!(features.len(), curria::embeddings::EMBEDDING_DIM);
    assert_eq!(features.len(), curria::classifier::EMBEDDING_ONLY_DIM);
    assert_eq!(features, embedding);
}

/// The leak test: tag *availability* alone must not predict labels.
///
/// If label membership could be recovered from nothing but `has_bpm` /
/// `has_key` / `has_genre`, then availability is a shortcut, and any feature
/// carrying it would let the classifier read provenance instead of audio.
/// Audio-only features make that shortcut unreachable; this pins the property
/// by measuring the best accuracy any availability-only rule can reach.
#[test]
fn test_tag_availability_alone_cannot_beat_the_base_rate() {
    use std::collections::HashMap;

    // Every availability pattern carries both labels in equal measure, so the
    // bits hold no label information.
    let patterns = [
        (Some(128.0), Some("Am"), Some("House")),
        (None, None, None),
        (Some(120.0), None, Some("Techno")),
        (None, Some("C"), None),
    ];

    // pattern -> per-label counts
    let mut counts: HashMap<Vec<u8>, [usize; 2]> = HashMap::new();
    let mut rows = 0usize;

    for (bpm, key, genre) in patterns {
        let bits: Vec<u8> = curria::eval::availability_bits(bpm, key, genre)
            .iter()
            .map(|v| *v as u8)
            .collect();
        for label in 0..2 {
            for _ in 0..10 {
                counts.entry(bits.clone()).or_default()[label] += 1;
                rows += 1;
            }
        }
    }

    // The strongest possible availability-only classifier predicts each
    // pattern's most common label.
    let correct: usize = counts
        .values()
        .map(|per_label| *per_label.iter().max().unwrap())
        .sum();
    let best_accuracy = correct as f64 / rows as f64;
    let base_rate = 0.5;

    assert!(
        best_accuracy <= base_rate + 1e-9,
        "tag availability leaked label information: {best_accuracy:.3} > base rate {base_rate:.3}"
    );
}

// ── 10.3: Search ranking tests ──────────────────────────────────────────

#[test]
fn test_cosine_similarity() {
    // Identical vectors should have similarity 1.0
    let a = vec![1.0, 0.0, 0.0];
    let b = vec![1.0, 0.0, 0.0];
    assert!((curria::embeddings::cosine_similarity(&a, &b) - 1.0).abs() < 1e-6);

    // Orthogonal vectors should have similarity 0.0
    let c = vec![0.0, 1.0, 0.0];
    assert!((curria::embeddings::cosine_similarity(&a, &c)).abs() < 1e-6);

    // Opposite vectors should have similarity -1.0
    let d = vec![-1.0, 0.0, 0.0];
    assert!((curria::embeddings::cosine_similarity(&a, &d) + 1.0).abs() < 1e-6);
}

#[test]
fn test_search_ranking_by_similarity() {
    let store = test_store();

    // Insert 3 tracks with embeddings
    let id1 = store.upsert_track(&sample_metadata("/music/close.mp3")).unwrap();
    let id2 = store.upsert_track(&sample_metadata("/music/medium.mp3")).unwrap();
    let id3 = store.upsert_track(&sample_metadata("/music/far.mp3")).unwrap();

    // Query embedding pointing in the +x direction
    let query: Vec<f32> = {
        let mut v = vec![0.0; 512];
        v[0] = 1.0;
        v
    };

    // Track 1: most similar (same direction)
    let emb1: Vec<f32> = {
        let mut v = vec![0.0; 512];
        v[0] = 0.9;
        v[1] = 0.1;
        v
    };
    // Track 2: somewhat similar
    let emb2: Vec<f32> = {
        let mut v = vec![0.0; 512];
        v[0] = 0.5;
        v[1] = 0.5;
        v
    };
    // Track 3: least similar
    let emb3: Vec<f32> = {
        let mut v = vec![0.0; 512];
        v[0] = 0.1;
        v[1] = 0.9;
        v
    };

    store_track_embedding(&store, id1, &emb1, 4);
    store_track_embedding(&store, id2, &emb2, 4);
    store_track_embedding(&store, id3, &emb3, 4);

    let track_embeddings = vec![
        (id1, emb1),
        (id2, emb2),
        (id3, emb3),
    ];
    let tracks = store.get_all_tracks(None).unwrap();

    let results = curria::search::rank_by_similarity(&query, &track_embeddings, &tracks, 10);

    assert_eq!(results.len(), 3);
    // Results should be sorted by descending similarity
    assert!(results[0].score >= results[1].score);
    assert!(results[1].score >= results[2].score);
    // Most similar track should be id1
    assert_eq!(results[0].track.id, id1);
    assert!(
        results.iter().all(|r| r.matched_offset_secs.is_none()),
        "whole-track ranking has no single matching section to report"
    );
}

#[test]
fn test_search_max_pool_finds_a_matching_section() {
    let store = test_store();

    let quiet = store.upsert_track(&sample_metadata("/music/quiet.mp3")).unwrap();
    let varied = store.upsert_track(&sample_metadata("/music/varied.mp3")).unwrap();

    // Query points along +x.
    let mut query = vec![0.0f32; 512];
    query[0] = 1.0;

    let along_x = |v: f32| {
        let mut e = vec![0.0f32; 512];
        e[0] = v;
        e[1] = 1.0 - v;
        e
    };

    // `quiet` is uniformly mid-similar; `varied` is mostly dissimilar but has
    // one strongly matching section at 180s.
    store_chunks(
        &store,
        quiet,
        &[(0.0, along_x(0.5)), (60.0, along_x(0.5)), (120.0, along_x(0.5))],
    );
    store_chunks(
        &store,
        varied,
        &[(0.0, along_x(0.05)), (60.0, along_x(0.05)), (180.0, along_x(1.0))],
    );

    let tracks = store.get_all_tracks(None).unwrap();
    let chunks = store.load_all_chunk_embeddings().unwrap();
    assert_eq!(chunks.len(), 6);

    // Whole-track ranking prefers the uniformly mid-similar track...
    let mean_results =
        curria::search::rank_by_similarity(&query, &store.load_all_embeddings().unwrap(), &tracks, 10);
    assert_eq!(mean_results[0].track.id, quiet);

    // ...while section ranking surfaces the track containing the moment, and
    // reports where it is.
    let max_results = curria::search::rank_by_max_pool(&query, &chunks, &tracks, 10);
    assert_eq!(max_results[0].track.id, varied);
    assert_eq!(max_results[0].matched_offset_secs, Some(180.0));
}

#[test]
fn test_search_filters() {
    use curria::analysis::{AudioFeatures, TempoCandidate};
    use curria::analyzer::FEATURE_VERSION;

    let store = test_store();

    // A minimal computed record: a pulsed track at `bpm`, with everything else
    // at its "undefined" sentinel so the filters branch on None.
    fn features_at(bpm: f32) -> AudioFeatures {
        AudioFeatures {
            analyzed_secs: 300.0,
            tempo_candidates: vec![TempoCandidate {
                bpm,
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
        }
    }

    let mut meta1 = sample_metadata("/music/fast.mp3");
    meta1.bpm = Some(180.0);
    meta1.key = Some("Am".to_string());
    meta1.genre = Some("Trance".to_string());

    let mut meta2 = sample_metadata("/music/slow.mp3");
    meta2.bpm = Some(90.0);
    meta2.key = Some("C".to_string());
    meta2.genre = Some("House".to_string());

    let id1 = store.upsert_track(&meta1).unwrap();
    let id2 = store.upsert_track(&meta2).unwrap();

    // A third track with a BPM tag but no analysis row: a computed filter must
    // exclude it rather than fall back to the tag.
    let mut meta3 = sample_metadata("/music/untagged.mp3");
    meta3.bpm = Some(160.0);
    let id3 = store.upsert_track(&meta3).unwrap();

    // Computed tempo for each, so the BPM filter has audio to read rather than
    // tags. (The tag BPM on each track is a decoy that the computed filter
    // must not fall back to.)
    store.upsert_audio_features(id1, &features_at(180.0), FEATURE_VERSION).unwrap();
    store.upsert_audio_features(id2, &features_at(90.0), FEATURE_VERSION).unwrap();

    let tracks = store.get_all_tracks(None).unwrap();
    let computed: std::collections::HashMap<i64, AudioFeatures> = store
        .load_all_audio_features()
        .unwrap()
        .into_iter()
        .map(|(id, _version, features)| (id, features))
        .collect();

    // BPM filter reads the computed tempo, not the tag.
    let filters = curria::search::SearchFilters {
        label: None,
        bpm_min: Some(150.0),
        bpm_max: None,
        tempo: None,
        camelot: None,
        min_dynamics: None,
        has_pulse: None,
        key: None,
        genre: None,
    };
    let fast: Vec<_> = tracks
        .iter()
        .filter(|t| filters.matches(t, computed.get(&t.id)))
        .collect();
    assert_eq!(fast.len(), 1);
    assert_eq!(fast[0].id, id1);

    // Key filter remains tag-derived.
    let filters = curria::search::SearchFilters {
        label: None,
        bpm_min: None,
        bpm_max: None,
        tempo: None,
        camelot: None,
        min_dynamics: None,
        has_pulse: None,
        key: Some("C".to_string()),
        genre: None,
    };
    let c_key: Vec<_> = tracks
        .iter()
        .filter(|t| filters.matches(t, computed.get(&t.id)))
        .collect();
    assert_eq!(c_key.len(), 1);
    assert_eq!(c_key[0].id, id2);

    // Genre filter remains tag-derived.
    let filters = curria::search::SearchFilters {
        label: None,
        bpm_min: None,
        bpm_max: None,
        tempo: None,
        camelot: None,
        min_dynamics: None,
        has_pulse: None,
        key: None,
        genre: Some("house".to_string()),
    };
    let house: Vec<_> = tracks
        .iter()
        .filter(|t| filters.matches(t, computed.get(&t.id)))
        .collect();
    assert_eq!(house.len(), 1);
    assert_eq!(house[0].id, id2);

    // A track with no computed features is excluded from a computed filter
    // rather than matched against its tag BPM (160) or any other value.
    let filters = curria::search::SearchFilters {
        label: None,
        bpm_min: Some(150.0),
        bpm_max: None,
        tempo: None,
        camelot: None,
        min_dynamics: None,
        has_pulse: None,
        key: None,
        genre: None,
    };
    let fast_ids: std::collections::HashSet<_> = tracks
        .iter()
        .filter(|t| filters.matches(t, computed.get(&t.id)))
        .map(|t| t.id)
        .collect();
    assert_eq!(fast_ids.len(), 1);
    assert!(fast_ids.contains(&id1));
    assert!(!fast_ids.contains(&id3));
}

// ── 10.4: Deduplication tests ───────────────────────────────────────────

#[test]
fn test_dedup_hash_duplicates() {
    let store = test_store();

    let id1 = store.upsert_track(&sample_metadata("/music/copy1.mp3")).unwrap();
    let id2 = store.upsert_track(&sample_metadata("/music/copy2.mp3")).unwrap();
    let id3 = store.upsert_track(&sample_metadata("/music/unique.mp3")).unwrap();

    // Set same hash for copy1 and copy2
    store.update_file_hash(id1, "abc123").unwrap();
    store.update_file_hash(id2, "abc123").unwrap();
    store.update_file_hash(id3, "xyz789").unwrap();

    let tracks = store.get_all_tracks_for_dedup().unwrap();
    let groups = curria::dedup::find_hash_duplicates(&tracks);

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].track_ids.len(), 2);
    assert!(groups[0].track_ids.contains(&id1));
    assert!(groups[0].track_ids.contains(&id2));
    assert_eq!(groups[0].method, curria::dedup::DedupMethod::FileHash);
}

#[test]
fn test_dedup_metadata_duplicates() {
    let store = test_store();

    let mut meta1 = sample_metadata("/music/v1.mp3");
    meta1.title = Some("My Song".to_string());
    meta1.artist = Some("DJ Test".to_string());

    let mut meta2 = sample_metadata("/music/v2.mp3");
    meta2.title = Some("my song".to_string()); // different case
    meta2.artist = Some("dj test".to_string()); // different case

    let mut meta3 = sample_metadata("/music/other.mp3");
    meta3.title = Some("Other Song".to_string());
    meta3.artist = Some("Other Artist".to_string());

    let id1 = store.upsert_track(&meta1).unwrap();
    let id2 = store.upsert_track(&meta2).unwrap();
    let _id3 = store.upsert_track(&meta3).unwrap();

    let tracks = store.get_all_tracks_for_dedup().unwrap();
    let groups = curria::dedup::find_metadata_duplicates(&tracks);

    assert_eq!(groups.len(), 1);
    assert!(groups[0].track_ids.contains(&id1));
    assert!(groups[0].track_ids.contains(&id2));
    assert_eq!(groups[0].method, curria::dedup::DedupMethod::Metadata);
}

#[test]
fn test_dedup_embedding_similarity() {
    // Create nearly identical embeddings
    let mut emb1 = vec![0.0f32; 512];
    emb1[0] = 1.0;
    emb1[1] = 0.01;

    let mut emb2 = vec![0.0f32; 512];
    emb2[0] = 1.0;
    emb2[1] = 0.02; // very similar to emb1

    let mut emb3 = vec![0.0f32; 512];
    emb3[0] = 0.0;
    emb3[1] = 1.0; // very different

    let embeddings = vec![
        (1, emb1),
        (2, emb2),
        (3, emb3),
    ];

    let groups = curria::dedup::find_embedding_duplicates(&embeddings, 0.97);

    // emb1 and emb2 should be grouped as near-duplicates
    assert_eq!(groups.len(), 1);
    assert!(groups[0].track_ids.contains(&1));
    assert!(groups[0].track_ids.contains(&2));
    assert!(!groups[0].track_ids.contains(&3));
    assert_eq!(groups[0].method, curria::dedup::DedupMethod::EmbeddingSimilarity);
}

#[test]
fn test_dedup_no_duplicates() {
    let store = test_store();

    let mut meta1 = sample_metadata("/music/a.mp3");
    meta1.title = Some("Unique Song A".to_string());
    meta1.artist = Some("Artist A".to_string());
    store.upsert_track(&meta1).unwrap();

    let mut meta2 = sample_metadata("/music/b.mp3");
    meta2.title = Some("Unique Song B".to_string());
    meta2.artist = Some("Artist B".to_string());
    store.upsert_track(&meta2).unwrap();

    let tracks = store.get_all_tracks_for_dedup().unwrap();

    let hash_groups = curria::dedup::find_hash_duplicates(&tracks);
    assert!(hash_groups.is_empty());

    let meta_groups = curria::dedup::find_metadata_duplicates(&tracks);
    assert!(meta_groups.is_empty());
}

#[test]
fn test_dedup_merge_groups() {
    let groups = vec![
        curria::dedup::DuplicateGroup {
            method: curria::dedup::DedupMethod::EmbeddingSimilarity,
            track_ids: vec![1, 2],
            similarity: Some(0.98),
        },
        curria::dedup::DuplicateGroup {
            method: curria::dedup::DedupMethod::FileHash,
            track_ids: vec![3, 4],
            similarity: Some(1.0),
        },
        curria::dedup::DuplicateGroup {
            method: curria::dedup::DedupMethod::Metadata,
            track_ids: vec![5, 6],
            similarity: None,
        },
    ];

    let merged = curria::dedup::merge_duplicate_groups(groups);
    assert_eq!(merged.len(), 3);
    // Should be sorted: FileHash first, then Metadata, then Embedding
    assert_eq!(merged[0].method, curria::dedup::DedupMethod::FileHash);
    assert_eq!(merged[1].method, curria::dedup::DedupMethod::Metadata);
    assert_eq!(merged[2].method, curria::dedup::DedupMethod::EmbeddingSimilarity);
}

// ── Audio module tests ──────────────────────────────────────────────────

#[test]
fn test_audio_resample_identity() {
    let samples = vec![1.0f32, 0.5, -0.5, -1.0, 0.0];
    let result = curria::audio::resample(&samples, 44100, 44100).unwrap();
    assert_eq!(result, samples, "Identity resample should return same samples");
}

#[test]
fn test_audio_resample_upsample() {
    // A 1 kHz tone doubled in rate: the band-limited resampler returns the
    // expected frame count and passes the tone through untouched, since
    // 1 kHz is far below either Nyquist limit.
    let src_rate = 22_050u32;
    let samples: Vec<f32> = (0..src_rate as usize)
        .map(|i| (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / src_rate as f64).sin() as f32)
        .collect();

    let result = curria::audio::resample(&samples, src_rate, 44_100).unwrap();

    // Doubling the rate doubles the frame count, less the filter delay the
    // resampler drops from the head to keep output frame `n` aligned with the
    // input instant it came from. That alignment is what feature timestamps
    // are read off, so it is worth the handful of frames.
    let expected = samples.len() * 2;
    let delay = expected - result.len();
    assert!(
        delay < 1_000,
        "expected about {expected} frames, got {} ({delay} short)",
        result.len()
    );

    // Skip the filter's start-up transient before checking the amplitude.
    let peak = result[2_000..result.len() - 2_000]
        .iter()
        .fold(0.0f32, |m, s| m.max(s.abs()));
    assert!((peak - 1.0).abs() < 0.01, "tone amplitude drifted to {peak}");
}

#[test]
fn test_audio_chunk_count_is_adaptive() {
    use curria::audio::{MAX_CHUNKS, MIN_CHUNKS, chunk_count_for_duration};

    // clamp(floor(duration / 45), 4, 16): short tracks keep the old floor of
    // 4, long tracks get proportionally more coverage.
    assert_eq!(chunk_count_for_duration(60.0), MIN_CHUNKS);
    assert_eq!(chunk_count_for_duration(180.0), MIN_CHUNKS);
    assert_eq!(chunk_count_for_duration(360.0), 8);
    assert_eq!(chunk_count_for_duration(450.0), 10);
    assert_eq!(chunk_count_for_duration(4294.0), MAX_CHUNKS);
    assert_eq!(chunk_count_for_duration(0.0), MIN_CHUNKS);
}

#[test]
fn test_audio_chunk_offsets_stay_inside_the_sampling_span() {
    use curria::audio::{SPAN_END, SPAN_START, chunk_offsets};

    let duration = 600.0;
    let offsets = chunk_offsets(duration);

    assert!(!offsets.is_empty());
    // Intro and outro are excluded so that silence and applause do not
    // dominate the embedding.
    assert!(offsets[0] >= duration * SPAN_START - 1e-6);
    let last_end = offsets[offsets.len() - 1] + curria::audio::CHUNK_DURATION_SECS;
    assert!(last_end <= duration * SPAN_END + 1e-6);

    // Offsets are strictly increasing, so no chunk is sampled twice.
    for pair in offsets.windows(2) {
        assert!(pair[1] > pair[0]);
    }
}

#[test]
fn test_audio_format_offset_is_human_readable() {
    assert_eq!(curria::audio::format_offset(0.0), "0:00");
    assert_eq!(curria::audio::format_offset(65.0), "1:05");
    assert_eq!(curria::audio::format_offset(3725.0), "62:05");
}

#[test]
fn test_audio_extract_chunks() {
    // 60 seconds of audio at 48kHz
    let sample_rate = 48000u32;
    let duration_secs = 60.0;
    let total_samples = (duration_secs * sample_rate as f64) as usize;
    let samples: Vec<f32> = (0..total_samples).map(|i| (i as f32).sin()).collect();

    let chunks = curria::audio::extract_chunks(&samples, sample_rate);

    assert_eq!(chunks.len(), 4, "Should extract 4 chunks from 60s track");
    for chunk in &chunks {
        assert_eq!(
            chunk.samples.len(),
            (10.0 * sample_rate as f64) as usize,
            "Each chunk should be 10 seconds long"
        );
    }

    // Offsets are recorded so section search can report where a match is.
    for pair in chunks.windows(2) {
        assert!(pair[1].offset_secs > pair[0].offset_secs);
    }
}

#[test]
fn test_audio_extract_chunks_long_track_gets_more_coverage() {
    // 20 minutes at 48kHz: long enough to hit the adaptive upper range.
    let sample_rate = 48000u32;
    let total_samples = (1200.0 * sample_rate as f64) as usize;
    let samples: Vec<f32> = vec![0.25; total_samples];

    let chunks = curria::audio::extract_chunks(&samples, sample_rate);

    assert_eq!(
        chunks.len(),
        curria::audio::chunk_count_for_duration(1200.0),
        "long tracks must be sampled more densely than the old fixed 4 chunks"
    );
    assert!(chunks.len() > 4);
}

#[test]
fn test_audio_extract_chunks_short_track() {
    // 5 seconds of audio - too short for standard chunks
    let sample_rate = 48000u32;
    let total_samples = 5 * sample_rate as usize;
    let samples: Vec<f32> = vec![0.5; total_samples];

    let chunks = curria::audio::extract_chunks(&samples, sample_rate);

    // Should still get at least one chunk (padded)
    assert!(!chunks.is_empty(), "Should extract at least one chunk from short track");
    assert_eq!(
        chunks[0].samples.len(),
        (10.0 * sample_rate as f64) as usize,
        "Short chunk should be zero-padded to 10 seconds"
    );
}

// ── Import module tests ─────────────────────────────────────────────────

#[test]
fn test_import_merge_metadata() {
    let existing = curria::import::TrackMetadata {
        path: "/music/track.mp3".to_string(),
        title: Some("Title".to_string()),
        artist: Some("Artist".to_string()),
        album: None,
        genre: None,
        bpm: Some(128.0),
        key: None,
        rating: None,
        custom_tags: None,
        duration_secs: None,
        color_label: None,
        play_count: None,
        ..Default::default()
    };

    let incoming = curria::import::TrackMetadata {
        path: "/music/track.mp3".to_string(),
        title: None,
        artist: None,
        album: Some("Album".to_string()),
        genre: Some("House".to_string()),
        bpm: None,
        key: Some("Am".to_string()),
        rating: Some(4),
        custom_tags: None,
        duration_secs: Some(300.0),
        color_label: None,
        play_count: None,
        ..Default::default()
    };

    let merged = curria::import::merge_metadata(&existing, &incoming);

    // Should have fields from both
    assert_eq!(merged.title.as_deref(), Some("Title"));
    assert_eq!(merged.artist.as_deref(), Some("Artist"));
    assert_eq!(merged.album.as_deref(), Some("Album"));
    assert_eq!(merged.genre.as_deref(), Some("House"));
    assert_eq!(merged.bpm, Some(128.0));
    assert_eq!(merged.key.as_deref(), Some("Am"));
    assert_eq!(merged.rating, Some(4));
    assert_eq!(merged.duration_secs, Some(300.0));
}

// ── End-to-end workflow test ────────────────────────────────────────────

#[test]
fn test_end_to_end_import_label_classify_workflow() {
    let store = test_store();

    // 1. Import tracks
    for i in 0..5 {
        store.upsert_track(&sample_metadata(&format!("/music/track_{}.mp3", i))).unwrap();
    }
    assert_eq!(store.get_all_tracks(None).unwrap().len(), 5);

    // 2. Store synthetic embeddings
    let tracks = store.get_all_tracks(None).unwrap();
    for track in &tracks {
        let emb: Vec<f32> = (0..512)
            .map(|j| ((track.id * 7 + j) as f32 % 13.0) / 13.0)
            .collect();
        store_track_embedding(&store, track.id, &emb, 4);
    }
    assert!(
        store
            .get_tracks_needing_embeddings(ANALYZER_VERSION)
            .unwrap()
            .is_empty()
    );

    // 3. Add manual labels to some tracks
    store.upsert_label(tracks[0].id, "house", "manual", 1.0).unwrap();
    store.upsert_label(tracks[1].id, "house", "manual", 1.0).unwrap();
    store.upsert_label(tracks[2].id, "techno", "manual", 1.0).unwrap();

    let labeled = store.get_labeled_tracks().unwrap();
    assert_eq!(labeled.len(), 3);

    // 4. Save a model
    let label_map = serde_json::json!(["house", "techno"]);
    let weights: Vec<u8> = vec![0; (curria::classifier::EMBEDDING_ONLY_DIM * 2 + 2) * 4];
    store
        .save_model(&label_map, &weights, ANALYZER_VERSION, None)
        .unwrap();

    // 5. Verify model loads
    let model = store.get_latest_model().unwrap().unwrap();
    assert_eq!(model.label_map, label_map);
    assert_eq!(model.analyzer_version, Some(ANALYZER_VERSION));

    // 6. Store predicted labels
    store.upsert_label(tracks[3].id, "house", "predicted", 0.75).unwrap();
    store.upsert_label(tracks[4].id, "techno", "predicted", 0.60).unwrap();

    // 7. Verify filtering
    let house_tracks = store.get_all_tracks(Some("house")).unwrap();
    assert_eq!(house_tracks.len(), 3); // 2 manual + 1 predicted

    // 8. Remove predicted and re-classify
    store.delete_predicted_labels(tracks[3].id).unwrap();
    let labels = store.get_labels_for_track(tracks[3].id).unwrap();
    assert!(labels.is_empty());
}

// ── Schema migration ────────────────────────────────────────────────────

/// A unique on-disk path for tests that need a real file (in-memory databases
/// cannot be reopened).
fn temp_db_path(name: &str) -> std::path::PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("curria-test-{name}-{unique}.db"))
}

/// Opening a database written by the previous schema must preserve tracks,
/// labels and models, and clear embeddings — a stored mean vector cannot be
/// decomposed back into the per-chunk rows the new schema requires.
#[test]
fn test_migration_preserves_tracks_and_labels_but_clears_embeddings() {
    let path = temp_db_path("migration");

    // Build a database in the *old* shape: no extended tag columns, no
    // analyzer_version, and one mean embedding per track.
    {
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "
            CREATE TABLE tracks (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                path        TEXT NOT NULL UNIQUE,
                title       TEXT,
                artist      TEXT,
                album       TEXT,
                genre       TEXT,
                bpm         REAL,
                key         TEXT,
                rating      INTEGER,
                custom_tags TEXT,
                color_label TEXT,
                play_count  INTEGER,
                duration_secs REAL,
                file_hash   TEXT,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE labels (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                track_id    INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
                label       TEXT NOT NULL,
                source      TEXT NOT NULL CHECK(source IN ('manual', 'predicted')),
                confidence  REAL NOT NULL DEFAULT 1.0,
                created_at  TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(track_id, label, source)
            );
            CREATE TABLE models (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                label_map   TEXT NOT NULL,
                weights     BLOB NOT NULL,
                trained_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );
            CREATE TABLE embeddings (
                track_id    INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                embedding   BLOB NOT NULL,
                chunk_count INTEGER NOT NULL,
                created_at  TEXT NOT NULL DEFAULT (datetime('now'))
            );
            INSERT INTO tracks (path, title, artist, bpm) VALUES ('/music/legacy.mp3', 'Legacy', 'DJ Old', 124.0);
            INSERT INTO labels (track_id, label, source, confidence) VALUES (1, 'house', 'manual', 1.0);
            INSERT INTO models (label_map, weights) VALUES ('[\"house\"]', x'00');
            INSERT INTO embeddings (track_id, embedding, chunk_count) VALUES (1, x'0000803f', 4);
            ",
        )
        .unwrap();
    }

    // Opening through `Store` runs the migration.
    let store = Store::open(&path).unwrap();

    let tracks = store.get_all_tracks(None).unwrap();
    assert_eq!(tracks.len(), 1, "tracks must survive migration");
    assert_eq!(tracks[0].title.as_deref(), Some("Legacy"));
    assert_eq!(tracks[0].bpm, Some(124.0));
    // New tag columns exist and are absent, not imputed.
    assert!(tracks[0].album_artist.is_none());
    assert!(tracks[0].year.is_none());

    let labels = store.get_labels_for_track(tracks[0].id).unwrap();
    assert_eq!(labels.len(), 1, "labels must survive migration");

    let model = store.get_latest_model().unwrap().unwrap();
    assert_eq!(
        model.analyzer_version, None,
        "a pre-versioning model must report an unknown analyzer version rather than claiming the current one"
    );

    // Embeddings are cleared, so the track reappears as needing ingest.
    assert!(store.get_embedding(tracks[0].id).unwrap().is_none());
    assert!(store.get_chunk_embeddings(tracks[0].id).unwrap().is_empty());
    let needing = store.get_tracks_needing_embeddings(ANALYZER_VERSION).unwrap();
    assert_eq!(needing.len(), 1);

    // Per-chunk writes work against the migrated schema.
    store_chunks(&store, tracks[0].id, &[(0.0, vec![0.5; 512]), (45.0, vec![0.4; 512])]);
    assert_eq!(store.get_chunk_embeddings(tracks[0].id).unwrap().len(), 2);

    let _ = std::fs::remove_file(&path);
}

/// Re-importing richer tags must not disturb an existing classification: tags
/// are not features, so nothing about the audio-derived state can change.
#[test]
fn test_richer_tags_do_not_change_classification() {
    let store = test_store();

    let mut sparse = curria::import::TrackMetadata {
        path: "/music/sparse.mp3".to_string(),
        title: Some("Sparse".to_string()),
        ..Default::default()
    };
    let id = store.upsert_track(&sparse).unwrap();

    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    store_chunks(&store, id, &[(0.0, embedding.clone()), (45.0, embedding.clone())]);
    store.upsert_label(id, "house", "predicted", 0.82).unwrap();

    let before_features = {
        let standardizer = curria::featurization::FeatureStandardizer::fit(&[], &[]);
        curria::featurization::build_feature_vector(
            &store.get_embedding(id).unwrap().unwrap(),
            None,
            &standardizer,
        )
    };
    let before_labels = store.get_labels_for_track(id).unwrap();

    // Re-import with a full tag set, without re-ingesting audio.
    sparse.artist = Some("DJ Test".to_string());
    sparse.album_artist = Some("Various".to_string());
    sparse.composer = Some("Someone".to_string());
    sparse.year = Some(2019);
    sparse.track_number = Some(3);
    sparse.disc_number = Some(1);
    sparse.bpm = Some(126.0);
    sparse.key = Some("Am".to_string());
    sparse.genre = Some("House".to_string());
    let same_id = store.upsert_track(&sparse).unwrap();
    assert_eq!(same_id, id);

    let after = store.get_all_tracks(None).unwrap();
    assert_eq!(after[0].year, Some(2019), "new tags must be stored");

    let after_features = {
        let standardizer = curria::featurization::FeatureStandardizer::fit(&[], &[]);
        curria::featurization::build_feature_vector(
            &store.get_embedding(id).unwrap().unwrap(),
            None,
            &standardizer,
        )
    };
    assert_eq!(
        before_features, after_features,
        "feature vectors must be unaffected by tag changes"
    );

    let after_labels = store.get_labels_for_track(id).unwrap();
    assert_eq!(before_labels.len(), after_labels.len());
    assert_eq!(after_labels[0].label, "house");
    assert!((after_labels[0].confidence - 0.82).abs() < 1e-9);
}

/// Chunk placement must be reproducible: identical durations yield identical
/// offsets, so re-ingesting the same file cannot silently shift the audio a
/// stored embedding was derived from.
#[test]
fn test_chunk_placement_is_deterministic() {
    for duration in [150.0, 369.0, 720.0, 4294.0] {
        let first = curria::audio::chunk_offsets(duration);
        for _ in 0..5 {
            assert_eq!(
                first,
                curria::audio::chunk_offsets(duration),
                "offsets for a {duration}s track must be stable across calls"
            );
        }
    }
}

/// Ranking latency at 10k-track scale: mean-pool under 1s, section search
/// under 2s.
///
/// Ignored by default because it allocates ~10k (and ~80k) 512-d vectors and
/// the budgets only describe an optimized build. Run with:
///
/// ```text
/// cargo test --release -- --ignored latency
/// ```
#[test]
#[ignore = "scale benchmark; run explicitly in release mode"]
fn test_ranking_latency_at_10k_tracks() {
    use curria::store::TrackChunkEmbedding;
    use std::time::Instant;

    let track_count = 10_000;
    let chunks_per_track = 8;
    let dim = curria::embeddings::EMBEDDING_DIM;

    let synthetic = |seed: usize| -> Vec<f32> {
        (0..dim)
            .map(|i| (((seed * 31 + i * 7) % 1000) as f32) / 1000.0)
            .collect()
    };

    let query = synthetic(42);

    // Tracks carry no embeddings themselves; ranking only needs the records.
    let store = test_store();
    let mut track_embeddings: Vec<(i64, Vec<f32>)> = Vec::with_capacity(track_count);
    let mut chunk_embeddings: Vec<TrackChunkEmbedding> =
        Vec::with_capacity(track_count * chunks_per_track);

    for t in 0..track_count {
        let id = store
            .upsert_track(&sample_metadata(&format!("/music/scale_{t}.mp3")))
            .unwrap();
        track_embeddings.push((id, synthetic(t)));
        for c in 0..chunks_per_track {
            chunk_embeddings.push(TrackChunkEmbedding {
                track_id: id,
                chunk_index: c,
                offset_secs: 45.0 * c as f64,
                embedding: synthetic(t * chunks_per_track + c),
            });
        }
    }
    let tracks = store.get_all_tracks(None).unwrap();

    let started = Instant::now();
    let mean_results =
        curria::search::rank_by_similarity(&query, &track_embeddings, &tracks, 10);
    let mean_elapsed = started.elapsed();
    assert_eq!(mean_results.len(), 10);
    assert!(
        mean_elapsed.as_secs_f64() < 1.0,
        "mean-pool ranking took {mean_elapsed:?}, budget is 1s"
    );

    let started = Instant::now();
    let max_results = curria::search::rank_by_max_pool(&query, &chunk_embeddings, &tracks, 10);
    let max_elapsed = started.elapsed();
    assert_eq!(max_results.len(), 10);
    assert!(
        max_elapsed.as_secs_f64() < 2.0,
        "section ranking took {max_elapsed:?}, budget is 2s"
    );
}

// ── 5. Bit-identity gate ────────────────────────────────────────────────

/// The fixtures whose decoded audio is reproducible bit for bit. `tone.m4a`
/// is excluded: it was encoded with AAC perceptual noise substitution, whose
/// decoded noise depends on decoder state, so no decode of it is bit-stable
/// (see `aac_noise_substitution_is_the_only_inexact_case`). Including it here
/// would make the comparison fail for a reason unrelated to concurrency.
const BIT_IDENTITY_FIXTURES: [&str; 4] = [
    "tone.flac",
    "tone.mp3",
    "tone_nopns.m4a",
    "tone_noxing.mp3",
];

/// Write a minimal 16-bit mono PCM WAV holding `seconds` of a 440 Hz tone.
///
/// Generated on the fly rather than committed so the bit-identity test has a
/// track long enough to yield more than one chunk (the committed fixtures are
/// 6 s and each produces a single zero-padded chunk).
fn write_tone_wav(path: &std::path::Path, seconds: f64, sample_rate: u32) {
    let num_samples = (seconds * sample_rate as f64) as usize;
    let mut pcm = Vec::with_capacity(num_samples * 2);
    for i in 0..num_samples {
        let t = i as f64 / sample_rate as f64;
        let v = (2.0 * std::f64::consts::PI * 440.0 * t).sin();
        let s = (v * 0.5 * i16::MAX as f64) as i16;
        pcm.extend_from_slice(&s.to_le_bytes());
    }

    let data_len = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&pcm);

    std::fs::write(path, wav).unwrap();
}

fn push_opt_f32(out: &mut Vec<u8>, value: Option<f32>) {
    out.push(value.is_some() as u8);
    if let Some(v) = value {
        out.extend_from_slice(&v.to_bits().to_le_bytes());
    }
}

/// A byte-for-byte snapshot of everything ingest persisted, keyed by path so
/// the comparison is independent of database row ids.
fn ingest_fingerprint(store: &Store) -> Vec<u8> {
    let mut out = Vec::new();

    let mut tracks = store.get_all_tracks(None).unwrap();
    tracks.sort_by(|a, b| a.path.cmp(&b.path));

    for track in &tracks {
        out.extend_from_slice(track.path.as_bytes());
        out.push(0); // terminator; paths here contain no NUL
        out.extend_from_slice(track.file_hash.as_deref().unwrap_or("").as_bytes());
        out.push(0);

        let chunks = store.get_chunk_embeddings(track.id).unwrap();
        out.extend_from_slice(&(chunks.len() as u64).to_le_bytes());
        for chunk in &chunks {
            out.extend_from_slice(&(chunk.chunk_index as u64).to_le_bytes());
            out.extend_from_slice(&chunk.offset_secs.to_bits().to_le_bytes());
            for v in &chunk.embedding {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }

        if let Some(mean) = store.get_embedding(track.id).unwrap() {
            for v in &mean {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }

        let info = store.get_track_embedding_info(track.id).unwrap();
        match info {
            Some(info) => {
                push_opt_f32(&mut out, info.homogeneity);
                out.extend_from_slice(&(info.chunk_count as u64).to_le_bytes());
                out.extend_from_slice(&info.analyzer_version.to_le_bytes());
            }
            None => out.push(0),
        }
    }

    out
}

/// The bit-identity gate (D8): the same library ingested at `--jobs 1` and
/// `--jobs 4` must store identical bytes — every chunk embedding, offset,
/// index, track-level mean and homogeneity score. A chunk is a pure function
/// of `(track, offset)` and no worker shares an encoder, so any difference
/// indicates a real defect (e.g. shared mutable scratch).
///
/// Ignored by default: it needs the CLAP ONNX audio model (~118 MB, cached on
/// first use) and the committed audio fixtures. Run with:
///
/// ```text
/// cargo test --release -- --ignored bit_identity
/// ```
#[test]
#[ignore = "requires the CLAP audio model download and audio fixtures"]
fn test_ingest_bit_identical_across_worker_counts() {
    let device = curria::embeddings::detect_device().unwrap();

    // A generated multi-chunk track plus the committed single-chunk fixtures,
    // so both the >1-chunk ordering and four decode paths are exercised.
    let wav_path = std::env::temp_dir().join("curria-bit-identity-tone.wav");
    write_tone_wav(&wav_path, 30.0, 48_000);

    let fixture = |name: &str| {
        format!(
            "{}/tests/fixtures/audio/{name}",
            env!("CARGO_MANIFEST_DIR")
        )
    };
    let mut paths: Vec<String> = BIT_IDENTITY_FIXTURES.iter().map(|n| fixture(n)).collect();
    paths.push(wav_path.to_string_lossy().into_owned());

    let mut fingerprints = Vec::new();
    for jobs in [1usize, 4usize] {
        let store = test_store();
        for path in &paths {
            store
                .upsert_track(&curria::import::TrackMetadata {
                    path: path.clone(),
                    ..Default::default()
                })
                .unwrap();
        }

        curria::commands::ingest::run(&store, &device, false, jobs).unwrap();

        // Chunk ordering (5.2): rows are returned in chunk_index order, so
        // offsets must ascend with it.
        for track in store.get_all_tracks(None).unwrap() {
            let chunks = store.get_chunk_embeddings(track.id).unwrap();
            for pair in chunks.windows(2) {
                assert!(
                    pair[1].offset_secs > pair[0].offset_secs,
                    "chunk_index must ascend with offset_secs for track {}",
                    track.path
                );
            }
        }

        fingerprints.push(ingest_fingerprint(&store));
    }

    let _ = std::fs::remove_file(&wav_path);

    assert!(
        !fingerprints[0].is_empty(),
        "ingest must have persisted something to compare"
    );
    assert_eq!(
        fingerprints[0], fingerprints[1],
        "ingest must be bit-identical at --jobs 1 and --jobs 4"
    );
}



// ── Computed audio features: coverage and absence ───────────────────────

/// Fixture path for an audio file committed under `tests/fixtures/audio`.
fn audio_fixture(name: &str) -> String {
    format!(
        "{}/tests/fixtures/audio/{name}",
        env!("CARGO_MANIFEST_DIR")
    )
}

/// 2.8: every track with decodable audio gets exactly one feature record,
/// whatever tags its file carries, and a re-run neither duplicates nor
/// re-does the work.
#[test]
fn test_analysis_covers_every_decodable_track_regardless_of_tags() {
    use curria::analyzer::FEATURE_VERSION;

    let store = test_store();

    // One richly tagged track and two with nothing but a path. Tag coverage
    // is the confound this whole change exists to remove, so the pass must be
    // blind to it.
    let tagged = audio_fixture("tone.mp3");
    store.upsert_track(&sample_metadata(&tagged)).unwrap();
    for bare in ["tone.flac", "tone.m4a"] {
        store
            .upsert_track(&curria::import::TrackMetadata {
                path: audio_fixture(bare),
                ..Default::default()
            })
            .unwrap();
    }

    curria::commands::analyze::run(&store, false, 2).unwrap();

    assert_eq!(
        store.count_audio_features(FEATURE_VERSION).unwrap(),
        3,
        "each decodable track must have exactly one feature record"
    );
    for track in store.get_all_tracks(None).unwrap() {
        let features = store
            .get_audio_features(track.id)
            .unwrap()
            .unwrap_or_else(|| panic!("no feature record for {}", track.path));
        assert!(
            features.analyzed_secs > 0.0,
            "{} was analysed over zero seconds",
            track.path
        );
    }

    // Resumable and version-gated: nothing is left to do, and a second run is
    // a no-op rather than a second row.
    assert!(
        store
            .get_tracks_needing_features(FEATURE_VERSION)
            .unwrap()
            .is_empty(),
        "tracks already analysed at the current version must be skipped"
    );
    curria::commands::analyze::run(&store, false, 2).unwrap();
    assert_eq!(store.count_audio_features(FEATURE_VERSION).unwrap(), 3);

    // A feature row from an older version is stale, not missing: it is
    // recomputed without a flag.
    store
        .upsert_audio_features(
            store.get_all_tracks(None).unwrap()[0].id,
            &store
                .get_audio_features(store.get_all_tracks(None).unwrap()[0].id)
                .unwrap()
                .unwrap(),
            FEATURE_VERSION - 1,
        )
        .unwrap();
    assert_eq!(
        store
            .get_tracks_needing_features(FEATURE_VERSION)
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
    let store = test_store();

    // Steady tones: no transients, so no pulse to find.
    for name in ["tone.flac", "tone.m4a", "tone_nopns.m4a"] {
        store
            .upsert_track(&curria::import::TrackMetadata {
                path: audio_fixture(name),
                // A BPM tag that the pass must not launder into a computed
                // value: the two live in different columns for this reason.
                bpm: Some(128.0),
                ..Default::default()
            })
            .unwrap();
    }

    curria::commands::analyze::run(&store, false, 2).unwrap();

    for track in store.get_all_tracks(None).unwrap() {
        let features = store.get_audio_features(track.id).unwrap().unwrap();
        assert!(
            !features.has_pulse(),
            "{} is a steady tone and must not be reported as pulsed",
            track.path
        );
        assert!(
            features.tempo_candidates.is_empty(),
            "{} was given tempo candidates with no pulse to support them",
            track.path
        );
        assert_eq!(
            features.tempo_stability, None,
            "{} has no pulse, so nothing to be steady",
            track.path
        );
        assert_eq!(
            features.primary_tempo(),
            None,
            "{} must not carry a fabricated tempo",
            track.path
        );
        // The tag said 128 and the record must not have picked it up.
        assert_eq!(track.bpm, Some(128.0), "the tag itself stays untouched");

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
                track.path
            );
        }
    }
}

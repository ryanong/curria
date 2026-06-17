//! Integration tests for curria DJ music classifier.
//!
//! These tests exercise the database layer, import pipeline, classifier,
//! search ranking, and deduplication without requiring real audio files
//! or CLAP model downloads.

use std::path::Path;

// ── Test helpers ────────────────────────────────────────────────────────

/// Create a temporary in-memory database for testing.
fn test_store() -> curria::store::Store {
    curria::store::Store::open(Path::new(":memory:")).expect("Failed to open in-memory DB")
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
    store.upsert_embedding(track_id, &embedding, 4).unwrap();

    // Verify storage
    let loaded = store.get_embedding(track_id).unwrap().expect("Embedding should exist");
    assert_eq!(loaded.len(), 512);
    for (a, b) in embedding.iter().zip(loaded.iter()) {
        assert!((a - b).abs() < 1e-6, "Embedding values should roundtrip exactly");
    }

    // Verify tracks without embeddings excludes this track
    let without = store.get_tracks_without_embeddings().unwrap();
    assert!(without.iter().all(|t| t.id != track_id));
}

#[test]
fn test_store_tracks_without_embeddings() {
    let store = test_store();
    let id1 = store.upsert_track(&sample_metadata("/music/a.mp3")).unwrap();
    let id2 = store.upsert_track(&sample_metadata("/music/b.mp3")).unwrap();

    // Only embed one
    let emb: Vec<f32> = vec![0.0; 512];
    store.upsert_embedding(id1, &emb, 4).unwrap();

    let without = store.get_tracks_without_embeddings().unwrap();
    assert_eq!(without.len(), 1);
    assert_eq!(without[0].id, id2);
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
fn test_store_labeled_and_unlabeled_tracks() {
    let store = test_store();
    let id1 = store.upsert_track(&sample_metadata("/music/labeled.mp3")).unwrap();
    let id2 = store.upsert_track(&sample_metadata("/music/unlabeled.mp3")).unwrap();

    store.upsert_label(id1, "techno", "manual", 1.0).unwrap();

    let labeled = store.get_labeled_tracks().unwrap();
    assert_eq!(labeled.len(), 1);
    assert_eq!(labeled[0].0.id, id1);

    let unlabeled = store.get_unlabeled_tracks().unwrap();
    assert_eq!(unlabeled.len(), 2); // id2 has no predicted labels, id1 also has no predicted
}

#[test]
fn test_store_model_save_and_load() {
    let store = test_store();

    let label_map = serde_json::json!(["house", "techno", "trance"]);
    let weights: Vec<u8> = vec![1, 2, 3, 4, 5, 6, 7, 8];

    let model_id = store.save_model(&label_map, &weights).unwrap();
    assert!(model_id > 0);

    let (loaded_map, loaded_weights) = store
        .get_latest_model()
        .unwrap()
        .expect("Model should exist");

    assert_eq!(loaded_map, label_map);
    assert_eq!(loaded_weights, weights);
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
    store.upsert_embedding(id, &vec![0.0; 512], 4).unwrap();

    store.remove_track(id).unwrap();

    let tracks = store.get_all_tracks(None).unwrap();
    assert!(tracks.is_empty());

    let labels = store.get_labels_for_track(id).unwrap();
    assert!(labels.is_empty());

    let emb = store.get_embedding(id).unwrap();
    assert!(emb.is_none());
}

// ── 10.2: Classifier tests with synthetic data ─────────────────────────

#[test]
fn test_classifier_train_and_predict() {
    use candle_core::{DType, Device, Tensor};

    let device = Device::Cpu;
    let num_labels = 3;
    let classifier = curria::classifier::MultiLabelClassifier::new(num_labels, &device).unwrap();

    // Create synthetic training data: 20 samples, FEATURE_DIM features
    let num_samples = 20;
    let feature_dim = curria::classifier::FEATURE_DIM;
    let features: Vec<f32> = (0..num_samples * feature_dim)
        .map(|i| ((i % 7) as f32 - 3.0) / 3.0)
        .collect();
    let labels: Vec<f32> = (0..num_samples * num_labels)
        .map(|i| if i % 3 == 0 { 1.0 } else { 0.0 })
        .collect();

    let features_t = Tensor::from_vec(features, &[num_samples, feature_dim], &device).unwrap();
    let labels_t = Tensor::from_vec(labels, &[num_samples, num_labels], &device).unwrap();

    let accuracies = classifier.train(&features_t, &labels_t, 10, 0.01).unwrap();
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
    let classifier = curria::classifier::MultiLabelClassifier::new(num_labels, &device).unwrap();

    let weights = classifier.serialize_weights().unwrap();
    let expected_size = (curria::classifier::FEATURE_DIM * num_labels + num_labels) * 4;
    assert_eq!(weights.len(), expected_size);

    // Should be loadable
    let _loaded = curria::classifier::MultiLabelClassifier::from_weights(
        &weights, num_labels, &device,
    ).unwrap();
}

#[test]
fn test_build_feature_vector() {
    let embedding = vec![0.5f32; 512];
    let features = curria::classifier::build_feature_vector(&embedding, Some(140.0), Some("Am"));
    assert_eq!(features.len(), curria::classifier::FEATURE_DIM);

    // Check BPM normalization: (140 - 60) / 140 = 0.571...
    let bpm_val = features[512];
    assert!((bpm_val - 80.0 / 140.0).abs() < 1e-3);

    // Check key encoding: Am should set index 512 + 1 + 9 + 12 = 534 (A=9, minor offset=12)
    let key_start = 513;
    let a_minor_idx = key_start + 9 + 12; // A is index 9, minor adds 12
    assert_eq!(features[a_minor_idx], 1.0);
}

#[test]
fn test_build_feature_vector_defaults() {
    let embedding = vec![0.0f32; 512];
    let features = curria::classifier::build_feature_vector(&embedding, None, None);
    assert_eq!(features.len(), curria::classifier::FEATURE_DIM);

    // Default BPM should be 0.5
    assert_eq!(features[512], 0.5);

    // All key dims should be 0
    for i in 513..537 {
        assert_eq!(features[i], 0.0);
    }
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

    store.upsert_embedding(id1, &emb1, 4).unwrap();
    store.upsert_embedding(id2, &emb2, 4).unwrap();
    store.upsert_embedding(id3, &emb3, 4).unwrap();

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
}

#[test]
fn test_search_filters() {
    let store = test_store();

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

    let tracks = store.get_all_tracks(None).unwrap();

    // BPM filter
    let filters = curria::search::SearchFilters {
        label: None,
        bpm_min: Some(150.0),
        bpm_max: None,
        key: None,
        genre: None,
    };
    let fast: Vec<_> = tracks.iter().filter(|t| filters.matches(t)).collect();
    assert_eq!(fast.len(), 1);
    assert_eq!(fast[0].id, id1);

    // Key filter
    let filters = curria::search::SearchFilters {
        label: None,
        bpm_min: None,
        bpm_max: None,
        key: Some("C".to_string()),
        genre: None,
    };
    let c_key: Vec<_> = tracks.iter().filter(|t| filters.matches(t)).collect();
    assert_eq!(c_key.len(), 1);
    assert_eq!(c_key[0].id, id2);

    // Genre filter
    let filters = curria::search::SearchFilters {
        label: None,
        bpm_min: None,
        bpm_max: None,
        key: None,
        genre: Some("house".to_string()),
    };
    let house: Vec<_> = tracks.iter().filter(|t| filters.matches(t)).collect();
    assert_eq!(house.len(), 1);
    assert_eq!(house[0].id, id2);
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
    let result = curria::audio::resample(&samples, 44100, 44100);
    assert_eq!(result, samples, "Identity resample should return same samples");
}

#[test]
fn test_audio_resample_upsample() {
    let samples = vec![0.0f32, 1.0];
    let result = curria::audio::resample(&samples, 22050, 44100);
    assert_eq!(result.len(), 4); // doubled length
    assert_eq!(result[0], 0.0);
    assert!((result[result.len() - 1] - 1.0).abs() < 0.1);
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
            chunk.len(),
            (10.0 * sample_rate as f64) as usize,
            "Each chunk should be 10 seconds long"
        );
    }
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
        chunks[0].len(),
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
        store.upsert_embedding(track.id, &emb, 4).unwrap();
    }
    assert!(store.get_tracks_without_embeddings().unwrap().is_empty());

    // 3. Add manual labels to some tracks
    store.upsert_label(tracks[0].id, "house", "manual", 1.0).unwrap();
    store.upsert_label(tracks[1].id, "house", "manual", 1.0).unwrap();
    store.upsert_label(tracks[2].id, "techno", "manual", 1.0).unwrap();

    let labeled = store.get_labeled_tracks().unwrap();
    assert_eq!(labeled.len(), 3);

    // 4. Save a model
    let label_map = serde_json::json!(["house", "techno"]);
    let weights: Vec<u8> = vec![0; (curria::classifier::FEATURE_DIM * 2 + 2) * 4];
    store.save_model(&label_map, &weights).unwrap();

    // 5. Verify model loads
    let (loaded_map, _) = store.get_latest_model().unwrap().unwrap();
    assert_eq!(loaded_map, label_map);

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

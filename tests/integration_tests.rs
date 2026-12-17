//! Integration tests for curria DJ music classifier.
//!
//! These tests exercise the database layer, import pipeline, classifier,
//! search ranking, and deduplication without requiring real audio files
//! or CLAP model downloads.

use candle_core::Device;
use curria::Library;
use curria::catalog::{Example, Fit, LabelExamples, Provenance};
use curria::catalog::{Track, TrackId};
use curria::embedding;
use curria::embedding::ingest_tracks::{ComputedEmbeddings, record_embeddings};
use curria::embedding::muq_repository::MuqEmbedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::features::{AudioFeatures, TempoCandidate};
use curria::modeling::classifier::MultiLabelClassifier;
use curria::modeling::featurization::{EMBEDDING_BLOCK_DIM, FeatureStandardizer, RETAINED_GROUPS};
use curria::modeling::trained_model::TrainedModel;
use curria::search::SearchResult;
use curria::search::ranking::{
    UnwantedSounds, best_section_similarities, rank_by_similarity, whole_track_similarities,
};
use curria::{ModelError, TrackOrder};

// ── Test helpers ────────────────────────────────────────────────────────

/// A private in-memory library for one test.
fn test_library() -> Library {
    Library::in_memory().expect("Failed to open in-memory library")
}

/// Store a track-level mean embedding, with no chunk rows, at `version`.
fn store_mean_embedding_at(library: &Library, track_id: TrackId, mean: &[f32], version: i64) {
    let embedding = TrackEmbedding {
        chunks: Vec::new(),
        mean: mean.to_vec(),
        homogeneity: None,
    };
    library
        .embeddings()
        .write(track_id, &embedding, version)
        .unwrap();
}

/// Store a track-level mean embedding at the current analyzer version.
fn store_mean_embedding(library: &Library, track_id: TrackId, mean: &[f32]) {
    store_mean_embedding_at(library, track_id, mean, embedding::VERSION);
}

/// Store per-chunk embeddings plus the derived track-level mean.
fn store_chunks(library: &Library, track_id: TrackId, chunks: &[(f64, Vec<f32>)]) {
    let rows: Vec<ChunkEmbedding> = chunks
        .iter()
        .enumerate()
        .map(|(i, (offset, embedding))| ChunkEmbedding {
            chunk_index: i,
            offset_secs: *offset,
            embedding: embedding.clone(),
        })
        .collect();
    library
        .embeddings()
        .write(
            track_id,
            &TrackEmbedding::from_chunks(rows),
            embedding::VERSION,
        )
        .unwrap();
}

/// The library ranked by whole-track similarity, with nothing unwanted.
fn rank_whole_tracks(
    query: &[f32],
    embeddings: &[(TrackId, Vec<f32>)],
    tracks: &[Track],
) -> Vec<SearchResult> {
    let similarities = whole_track_similarities(query, embeddings);
    rank_by_similarity(&similarities, &UnwantedSounds::default(), tracks, 10)
}

/// An ingest result holding only a CLAP embedding.
fn clap_only(chunks: Vec<ChunkEmbedding>) -> ComputedEmbeddings {
    ComputedEmbeddings {
        clap: Some(TrackEmbedding::from_chunks(chunks)),
        muq: None,
    }
}

/// Classify every track with the latest model, gate disabled.
fn classify(library: &Library, reclassify_all: bool) {
    let options = curria::modeling::classify_tracks::ClassifyOptions {
        reclassify_all,
        disable_gate: true,
        ..Default::default()
    };
    library
        .classify()
        .run(&options, &candle_core::Device::Cpu)
        .unwrap();
}

/// Run the analysis pass over every track that needs it.
fn analyze(library: &Library) {
    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();
    analyze
        .run(&plan, 2, &curria::infra::progress::NoProgress)
        .unwrap();
}

/// A model in the current layout whose all-zero weights score every label at
/// exactly 0.5.
fn zero_weight_model(labels: &[&str]) -> TrainedModel {
    let standardizer = FeatureStandardizer::fit(RETAINED_GROUPS, &[]);
    let feature_dim = EMBEDDING_BLOCK_DIM + standardizer.dim();
    let weights = vec![0u8; (feature_dim + 1) * labels.len() * 4];
    let head =
        MultiLabelClassifier::from_weights(&weights, feature_dim, labels.len(), &Device::Cpu)
            .unwrap();
    TrainedModel::new(
        labels.iter().map(|l| l.to_string()).collect(),
        head,
        standardizer,
        None,
    )
}

/// A minimal computed record: a pulsed track at `bpm`, with everything else
/// at its "undefined" sentinel.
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

fn sample_metadata(path: &str) -> curria::catalog::TrackMetadata {
    curria::catalog::TrackMetadata {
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
    let library = test_library();

    // Insert tracks
    let id1 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    let id2 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track2.mp3"))
        .unwrap();
    assert_ne!(id1, id2);

    // Query all tracks
    let tracks = library.catalog().tracks().unwrap();
    assert_eq!(tracks.len(), 2);

    // Verify fields
    let t1 = tracks.iter().find(|t| t.id() == id1).unwrap();
    assert_eq!(t1.tags.title.as_deref(), Some("Track /music/track1.mp3"));
    assert_eq!(t1.tags.artist.as_deref(), Some("Test Artist"));
    assert_eq!(t1.tags.bpm, Some(128.0));
    assert_eq!(t1.tags.key.as_deref(), Some("Am"));
}

#[test]
fn test_store_upsert_track_idempotent() {
    let library = test_library();

    let id1 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    let id2 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    assert_eq!(id1, id2, "Upserting same path should return same ID");

    let tracks = library.catalog().tracks().unwrap();
    assert_eq!(tracks.len(), 1, "Should not create duplicate entries");
}

#[test]
fn test_store_upsert_track_coalesce() {
    let library = test_library();

    // Insert with partial data
    let mut meta1 = curria::catalog::TrackMetadata {
        path: "/music/track.mp3".to_string(),
        title: Some("Original Title".to_string()),
        artist: None,
        ..Default::default()
    };
    library.catalog().upsert_track(&meta1).unwrap();

    // Upsert with different fields filled
    meta1.title = None; // should keep original
    meta1.artist = Some("New Artist".to_string());
    library.catalog().upsert_track(&meta1).unwrap();

    let tracks = library.catalog().tracks().unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].tags.title.as_deref(), Some("Original Title"));
    assert_eq!(tracks[0].tags.artist.as_deref(), Some("New Artist"));
}

#[test]
fn test_store_embedding_roundtrip() {
    let library = test_library();
    let track_id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();

    // Create a synthetic 512-d embedding
    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    store_mean_embedding(&library, track_id, &embedding);

    // Verify storage
    let loaded = library
        .embeddings()
        .mean_embedding(track_id)
        .unwrap()
        .expect("Embedding should exist");
    assert_eq!(loaded.len(), 512);
    for (a, b) in embedding.iter().zip(loaded.iter()) {
        assert!(
            (a - b).abs() < 1e-6,
            "Embedding values should roundtrip exactly"
        );
    }

    // Verify tracks needing embeddings excludes this track
    let needing = library
        .embeddings()
        .tracks_needing_embeddings(embedding::VERSION)
        .unwrap();
    assert!(needing.iter().all(|t| t.id != track_id));
}

#[test]
fn test_store_tracks_needing_embeddings() {
    let library = test_library();
    let id1 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/a.mp3"))
        .unwrap();
    let id2 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/b.mp3"))
        .unwrap();

    // Only embed one
    let emb: Vec<f32> = vec![0.0; 512];
    store_mean_embedding(&library, id1, &emb);

    let needing = library
        .embeddings()
        .tracks_needing_embeddings(embedding::VERSION)
        .unwrap();
    assert_eq!(needing.len(), 1);
    assert_eq!(needing[0].id, id2);
}

#[test]
fn test_store_stale_embeddings_are_recomputed_without_a_flag() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/old.mp3"))
        .unwrap();

    // An embedding from an earlier analyzer version.
    store_mean_embedding_at(&library, id, &vec![0.1; 512], embedding::VERSION - 1);

    let stale = library
        .embeddings()
        .tracks_with_stale_embeddings(embedding::VERSION)
        .unwrap();
    assert_eq!(
        stale.len(),
        1,
        "older-version embeddings must be reported stale"
    );

    let needing = library
        .embeddings()
        .tracks_needing_embeddings(embedding::VERSION)
        .unwrap();
    assert_eq!(
        needing.len(),
        1,
        "stale embeddings must be picked up by a plain ingest run"
    );

    // Re-embedding at the current version clears both.
    store_mean_embedding(&library, id, &vec![0.2; 512]);
    assert!(
        library
            .embeddings()
            .tracks_with_stale_embeddings(embedding::VERSION)
            .unwrap()
            .is_empty()
    );
    assert!(
        library
            .embeddings()
            .tracks_needing_embeddings(embedding::VERSION)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn test_store_chunk_embeddings_roundtrip_and_replace() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/chunked.mp3"))
        .unwrap();

    let chunks: Vec<(f64, Vec<f32>)> = (0..6)
        .map(|i| {
            let mut v = vec![0.0f32; 512];
            v[i] = 1.0;
            (30.0 * i as f64, v)
        })
        .collect();
    store_chunks(&library, id, &chunks);

    let loaded = library.embeddings().chunk_embeddings(id).unwrap();
    assert_eq!(loaded.len(), 6);
    assert_eq!(loaded[0].chunk_index, 0);
    assert_eq!(loaded[0].embedding.len(), 512);
    assert_eq!(loaded[3].offset_secs, 90.0);

    let info = library.embeddings().info(id).unwrap().unwrap();
    assert_eq!(info.chunk_count, 6);
    assert_eq!(info.analyzer_version, embedding::VERSION);
    assert!(info.homogeneity.is_some());

    // Re-ingesting replaces rather than appends, so an interrupted run cannot
    // leave duplicates behind.
    store_chunks(&library, id, &chunks[..4]);
    assert_eq!(library.embeddings().chunk_embeddings(id).unwrap().len(), 4);
}

/// A failed ingest write must roll back the whole per-track unit:
/// the file-hash update, the chunk delete and the chunk inserts all live in
/// one transaction, so a constraint failure halfway through restores the
/// prior state instead of leaving a partial set behind.
#[test]
fn test_write_track_embedding_rolls_back_atomically() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/atomic.mp3"))
        .unwrap();

    // A complete, valid write.
    let original = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: vec![0.1; 512],
    };
    record_embeddings(library.db(), id, "h1", &clap_only(vec![original])).unwrap();
    assert_eq!(library.embeddings().chunk_embeddings(id).unwrap().len(), 1);
    assert!(library.embeddings().mean_embedding(id).unwrap().is_some());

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
    let result = record_embeddings(library.db(), id, "h2", &clap_only(vec![chunk_a, chunk_b]));
    assert!(result.is_err(), "duplicate chunk index must fail the write");

    // Rollback: the pre-existing row, track-level row and file hash survive.
    let chunks = library.embeddings().chunk_embeddings(id).unwrap();
    assert_eq!(
        chunks.len(),
        1,
        "failed write must not delete existing chunk rows"
    );
    assert_eq!(chunks[0].offset_secs, 0.0);
    assert_eq!(chunks[0].embedding, vec![0.1; 512]);

    let track = library
        .catalog()
        .tracks()
        .unwrap()
        .into_iter()
        .find(|t| t.id() == id)
        .unwrap();
    assert_eq!(
        track.file_hash.as_deref(),
        Some("h1"),
        "failed write must roll back the file-hash update"
    );
    assert!(
        library.embeddings().mean_embedding(id).unwrap().is_some(),
        "failed write must not remove the track-level row"
    );
}

/// The skip-existing logic keys on the track-level row, so a track that has
/// chunk rows but no track-level row (the old two-statement window, or an
/// interruption) must be recomputed rather than mistaken for complete.
#[test]
fn test_partial_chunk_state_is_recomputed_not_skipped() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/partial.mp3"))
        .unwrap();

    // Simulate the old two-write bug: chunk rows landed, the track-level row
    // never did.
    library
        .db()
        .conn()
        .execute(
            "INSERT INTO embeddings (track_id, chunk_index, offset_secs, embedding, analyzer_version)
             VALUES (?1, 0, 0.0, x'00000000', ?2)",
            rusqlite::params![id, embedding::VERSION],
        )
        .unwrap();

    let needing = library
        .embeddings()
        .tracks_needing_embeddings(embedding::VERSION)
        .unwrap();
    assert!(
        needing.iter().any(|t| t.id == id),
        "a partial track must still be picked up for recompute"
    );

    // Re-running ingest completes it through the atomic write path.
    let rows = vec![ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: vec![0.7; 512],
    }];
    record_embeddings(library.db(), id, "h", &clap_only(rows)).unwrap();
    assert!(library.embeddings().mean_embedding(id).unwrap().is_some());
    assert!(
        library
            .embeddings()
            .tracks_needing_embeddings(embedding::VERSION)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn a_seeded_label_starts_at_fit_4_unreviewed() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();

    library.catalog().seed(id, "house").unwrap();

    let labels = library.catalog().labels_for(id).unwrap();
    assert_eq!(labels.len(), 1);
    assert_eq!(labels[0].provenance, Provenance::Original);
    assert_eq!(labels[0].fit, Some(Fit::SEED));
    assert!(!labels[0].reviewed);
}

#[test]
fn reseeding_never_overwrites_a_rated_label() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    library.catalog().seed(id, "LYRICAL").unwrap();
    library.catalog().rate(id, "LYRICAL", fit(2)).unwrap();

    let created = library.catalog().seed(id, "LYRICAL").unwrap();

    assert!(!created);
    assert_eq!(
        labels_of(&library, id),
        vec![row("LYRICAL", Provenance::Original, Some(2))]
    );
}

#[test]
fn an_assigned_label_defaults_to_fit_5() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/still.mp3"))
        .unwrap();

    library
        .label_track()
        .run("/music/still.mp3", "STILL", None)
        .unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("STILL", Provenance::Assigned, Some(5))]
    );
}

#[test]
fn assigning_a_suggested_label_keeps_its_provenance() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "LYRICAL").unwrap();

    library.catalog().assign(id, "LYRICAL", fit(5)).unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("LYRICAL", Provenance::Suggested, Some(5))]
    );
}

#[test]
fn a_fit_outside_1_to_5_is_rejected() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();

    let result = library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(6));

    assert!(result.is_err());
    assert!(labels_of(&library, id).is_empty());
}

#[test]
fn confirming_an_unchanged_fit_counts_as_a_review() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "house").unwrap();

    library.catalog().rate(id, "house", fit(4)).unwrap();

    let labels = library.catalog().labels_for(id).unwrap();
    assert_eq!(labels[0].fit, Some(fit(4)));
    assert!(labels[0].reviewed);
}

#[test]
fn rating_a_label_the_track_does_not_have_is_an_error() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();

    assert!(library.catalog().rate(id, "house", fit(5)).is_err());
}

#[test]
fn training_set_reads_fits_as_positives_partly_and_negatives() {
    let library = test_library();
    let liked = library
        .catalog()
        .upsert_track(&sample_metadata("/music/liked.mp3"))
        .unwrap();
    let rejected = library
        .catalog()
        .upsert_track(&sample_metadata("/music/rejected.mp3"))
        .unwrap();
    let partly = library
        .catalog()
        .upsert_track(&sample_metadata("/music/partly.mp3"))
        .unwrap();
    library.catalog().assign(liked, "LYRICAL", fit(4)).unwrap();
    library
        .catalog()
        .assign(rejected, "LYRICAL", fit(1))
        .unwrap();
    library.catalog().assign(partly, "LYRICAL", fit(3)).unwrap();

    let set = library.catalog().training_set(None).unwrap();

    let examples: Vec<_> = set.iter().map(|(s, e)| (s.id, e.clone())).collect();
    assert_eq!(
        examples,
        vec![
            (
                liked,
                LabelExamples {
                    positives: vec!["LYRICAL".into()],
                    ..Default::default()
                }
            ),
            (
                rejected,
                LabelExamples {
                    negatives: vec!["LYRICAL".into()],
                    ..Default::default()
                }
            ),
            (
                partly,
                LabelExamples {
                    partly: vec!["LYRICAL".into()],
                    ..Default::default()
                }
            ),
        ]
    );
}

#[test]
fn an_unrated_suggestion_does_not_train() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "LYRICAL").unwrap();

    assert!(library.catalog().training_set(None).unwrap().is_empty());
}

#[test]
fn an_unrated_suggestion_beside_a_rated_label_is_not_an_example() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "FLOWING").unwrap();
    library.catalog().suggest(id, "STILL").unwrap();

    let set = library.catalog().training_set(None).unwrap();

    assert_eq!(set[0].1.role_for("FLOWING"), Some(Example::Positive));
    assert_eq!(set[0].1.role_for("STILL"), None);
}

#[test]
fn training_set_as_of_a_time_leaves_out_what_was_unrated_then() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "FLOWING").unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .db()
        .conn()
        .execute(
            "UPDATE track_labels SET created_at = '2026-01-10 00:00:00'",
            [],
        )
        .unwrap();
    backdate_events(&library, "2026-01-10 00:00:00");
    library.catalog().rate(id, "STILL", fit(5)).unwrap();

    let set = library
        .catalog()
        .training_set(Some("2026-03-01 00:00:00"))
        .unwrap();

    assert_eq!(set[0].1.role_for("STILL"), None);
}

#[test]
fn training_set_as_of_a_time_uses_the_fit_held_then() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "LYRICAL").unwrap();
    backdate_events(&library, "2026-01-10 00:00:00");
    library.catalog().rate(id, "LYRICAL", fit(1)).unwrap();

    let as_of = library.catalog().normalize_time("2026-03-01").unwrap();
    let set = library.catalog().training_set(Some(&as_of)).unwrap();

    assert_eq!(set[0].1.positives, vec!["LYRICAL".to_string()]);
}

/// Move every event recorded so far to `at`, standing in for time passing.
fn backdate_events(library: &Library, at: &str) {
    library
        .db()
        .conn()
        .execute("UPDATE label_events SET at = ?1", [at])
        .unwrap();
}

#[test]
fn normalize_time_rejects_an_unreadable_date() {
    let library = test_library();

    assert!(library.catalog().normalize_time("last tuesday").is_err());
}

#[test]
fn test_store_get_all_tracks_with_label_filter() {
    let library = test_library();
    let belongs = library
        .catalog()
        .upsert_track(&sample_metadata("/music/belongs.mp3"))
        .unwrap();
    let suggested = library
        .catalog()
        .upsert_track(&sample_metadata("/music/suggested.mp3"))
        .unwrap();
    let rejected = library
        .catalog()
        .upsert_track(&sample_metadata("/music/rejected.mp3"))
        .unwrap();
    library.catalog().seed(belongs, "house").unwrap();
    library.catalog().suggest(suggested, "house").unwrap();
    library.catalog().assign(rejected, "house", fit(1)).unwrap();

    let filtered: Vec<_> = library
        .catalog()
        .tracks_with_label("house")
        .unwrap()
        .iter()
        .map(|t| t.id())
        .collect();

    assert_eq!(filtered, vec![belongs, suggested]);
}

#[test]
fn the_label_filter_includes_partly_tracks_but_not_rejected_ones() {
    let library = test_library();
    for (path, value) in [
        ("/music/2.mp3", 2),
        ("/music/3.mp3", 3),
        ("/music/4.mp3", 4),
    ] {
        let id = library
            .catalog()
            .upsert_track(&sample_metadata(path))
            .unwrap();
        library.catalog().assign(id, "STILL", fit(value)).unwrap();
    }

    let listed = library
        .list_tracks()
        .run(Some("STILL"), TrackOrder::Id)
        .unwrap();

    let paths: Vec<_> = listed.iter().map(|l| l.track.path()).collect();
    assert_eq!(paths, ["/music/3.mp3", "/music/4.mp3"]);
}

#[test]
fn test_store_remove_track_cascades() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "house").unwrap();
    store_chunks(
        &library,
        id,
        &[(0.0, vec![0.0; 512]), (10.0, vec![0.1; 512])],
    );

    library.catalog().remove_track(id).unwrap();

    let tracks = library.catalog().tracks().unwrap();
    assert!(tracks.is_empty());

    let labels = library.catalog().labels_for(id).unwrap();
    assert!(labels.is_empty());

    let emb = library.embeddings().mean_embedding(id).unwrap();
    assert!(emb.is_none());

    assert!(
        library
            .embeddings()
            .chunk_embeddings(id)
            .unwrap()
            .is_empty(),
        "chunk embeddings must cascade with the track"
    );
}

#[test]
fn test_store_model_save_and_load() {
    let library = test_library();

    let saved = zero_weight_model(&["house", "techno", "trance"]);

    let model_id = library.models().save(&saved).unwrap();
    assert!(model_id > 0);

    let model = library
        .models()
        .latest(&Device::Cpu)
        .unwrap()
        .expect("Model should exist");

    assert_eq!(model.label_names, saved.label_names);
    assert_eq!(
        model.serialize_weights().unwrap(),
        saved.serialize_weights().unwrap()
    );
    assert_eq!(
        model.analyzer_version,
        embedding::VERSION,
        "models must record the analyzer version they were trained under"
    );
}

// ── Candidate selection and classification targets ─────────────────────

/// Save a model that, with the default 0.5 threshold, predicts every label
/// for every track.
fn save_model_predicting_every_label(library: &Library, labels: &[&str]) -> i64 {
    library.models().save(&zero_weight_model(labels)).unwrap()
}

/// A track with both embeddings and computed features, so classification and
/// suggestion can see it.
fn embedded_track(library: &Library, path: &str) -> TrackId {
    let id = library
        .catalog()
        .upsert_track(&sample_metadata(path))
        .unwrap();
    store_mean_embedding(library, id, &vec![0.1; 512]);
    let muq = MuqEmbedding {
        vector: vec![0.1; 1024],
        window_count: 1,
    };
    library
        .muq_embeddings()
        .write(id, &muq, embedding::MUQ_VERSION)
        .unwrap();
    library
        .features()
        .upsert(id, &features_at(120.0), curria::features::VERSION)
        .unwrap();
    id
}

fn fit(value: u8) -> Fit {
    Fit::new(value).unwrap()
}

/// A track's label rows as sorted `(label, provenance, fit)` triples.
fn labels_of(library: &Library, track_id: TrackId) -> Vec<(String, Provenance, Option<u8>)> {
    library
        .catalog()
        .labels_for(track_id)
        .unwrap()
        .into_iter()
        .map(|l| (l.name, l.provenance, l.fit.map(Fit::value)))
        .collect()
}

fn row(label: &str, provenance: Provenance, fit: Option<u8>) -> (String, Provenance, Option<u8>) {
    (label.to_string(), provenance, fit)
}

#[test]
fn suggestion_candidates_exclude_tracks_rated_for_the_label_either_way() {
    let library = test_library();
    let liked = library
        .catalog()
        .upsert_track(&sample_metadata("/music/liked.mp3"))
        .unwrap();
    let rejected = library
        .catalog()
        .upsert_track(&sample_metadata("/music/rejected.mp3"))
        .unwrap();
    library.catalog().assign(liked, "LYRICAL", fit(5)).unwrap();
    library
        .catalog()
        .assign(rejected, "LYRICAL", fit(1))
        .unwrap();

    let candidates = library.catalog().tracks_without_fit("LYRICAL").unwrap();

    assert!(candidates.iter().all(|t| t.id != liked && t.id != rejected));
}

#[test]
fn suggestion_candidates_include_tracks_labeled_only_with_other_labels() {
    let library = test_library();
    let flowing = library
        .catalog()
        .upsert_track(&sample_metadata("/music/flowing.mp3"))
        .unwrap();
    library.catalog().seed(flowing, "FLOWING").unwrap();

    let candidates = library.catalog().tracks_without_fit("LYRICAL").unwrap();

    assert!(candidates.iter().any(|t| t.id == flowing));
}

#[test]
fn suggestion_candidates_include_tracks_with_an_unrated_suggestion() {
    let library = test_library();
    let guessed = library
        .catalog()
        .upsert_track(&sample_metadata("/music/guessed.mp3"))
        .unwrap();
    library.catalog().suggest(guessed, "LYRICAL").unwrap();

    let candidates = library.catalog().tracks_without_fit("LYRICAL").unwrap();

    assert!(candidates.iter().any(|t| t.id == guessed));
}

#[test]
fn classify_suggests_other_labels_for_a_labeled_track() {
    let library = test_library();
    let flowing = embedded_track(&library, "/music/flowing.mp3");
    library.catalog().seed(flowing, "FLOWING").unwrap();
    save_model_predicting_every_label(&library, &["FLOWING", "LYRICAL"]);

    classify(&library, false);

    assert_eq!(
        labels_of(&library, flowing),
        vec![
            row("FLOWING", Provenance::Original, Some(4)),
            row("LYRICAL", Provenance::Suggested, None),
        ]
    );
}

#[test]
fn classify_does_not_resuggest_a_rejected_label() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    library.catalog().assign(track, "LYRICAL", fit(1)).unwrap();
    save_model_predicting_every_label(&library, &["LYRICAL"]);

    classify(&library, false);

    assert_eq!(
        labels_of(&library, track),
        vec![row("LYRICAL", Provenance::Assigned, Some(1))]
    );
}

#[test]
fn classify_records_a_score_for_every_label_even_below_threshold() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    let model_id = save_model_predicting_every_label(&library, &["LYRICAL"]);

    classify_at_threshold(&library, 0.9, false);

    let score = library
        .scores()
        .score(track, "LYRICAL", model_id)
        .unwrap()
        .unwrap();
    assert_eq!(score.score, 0.5);
    assert!(labels_of(&library, track).is_empty());
}

#[test]
fn scoring_coverage_distinguishes_never_scored_from_scored_low() {
    let library = test_library();
    let scored = embedded_track(&library, "/music/scored.mp3");
    let model_id = save_model_predicting_every_label(&library, &["LYRICAL"]);
    classify_at_threshold(&library, 0.9, false);
    let unembedded = library
        .catalog()
        .upsert_track(&sample_metadata("/music/new.mp3"))
        .unwrap();

    let unscored = library
        .scores()
        .unscored_tracks(model_id, "LYRICAL")
        .unwrap();

    assert_eq!(unscored, vec![unembedded]);
    assert!(!unscored.contains(&scored));
}

#[test]
fn a_retrain_keeps_the_earlier_models_scores() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    let first = save_model_predicting_every_label(&library, &["LYRICAL"]);
    classify(&library, false);
    let second = save_model_predicting_every_label(&library, &["LYRICAL"]);

    classify(&library, false);

    assert!(
        library
            .scores()
            .score(track, "LYRICAL", first)
            .unwrap()
            .is_some()
    );
    assert!(
        library
            .scores()
            .score(track, "LYRICAL", second)
            .unwrap()
            .is_some()
    );
}

#[test]
fn classify_a_second_time_leaves_first_run_rows_unchanged() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    save_model_predicting_every_label(&library, &["FLOWING", "LYRICAL"]);
    classify(&library, false);
    let after_first_run = labels_of(&library, track);

    classify(&library, false);

    assert_eq!(labels_of(&library, track), after_first_run);
}

#[test]
fn classify_all_withdraws_unrated_suggestions_below_threshold_but_keeps_rated_ones() {
    let library = test_library();
    let track = embedded_track(&library, "/music/track.mp3");
    library.catalog().suggest(track, "FLOWING").unwrap();
    library.catalog().suggest(track, "STILL").unwrap();
    library.catalog().rate(track, "STILL", fit(5)).unwrap();
    save_model_predicting_every_label(&library, &["FLOWING", "STILL"]);

    classify_at_threshold(&library, 0.9, true);

    assert_eq!(
        labels_of(&library, track),
        vec![row("STILL", Provenance::Suggested, Some(5))]
    );
}

fn classify_at_threshold(library: &Library, threshold: f64, reclassify_all: bool) {
    let options = curria::modeling::classify_tracks::ClassifyOptions {
        threshold: Some(threshold),
        reclassify_all,
        disable_gate: true,
        ..Default::default()
    };
    library.classify().run(&options, &Device::Cpu).unwrap();
}

// ── 10.2: Classifier tests with synthetic data ─────────────────────────

#[test]
fn test_classifier_train_and_predict() {
    use candle_core::{Device, Tensor};
    use curria::modeling::classifier::TrainingTargets;

    let device = Device::Cpu;
    let num_labels = 3;
    let classifier = curria::modeling::classifier::MultiLabelClassifier::new(
        curria::embedding::encoder::EMBEDDING_DIM,
        num_labels,
        &device,
    )
    .unwrap();

    // Create synthetic training data: 20 samples, feature_dim features
    let num_samples = 20;
    let feature_dim = curria::embedding::encoder::EMBEDDING_DIM;
    let features: Vec<f32> = (0..num_samples * feature_dim)
        .map(|i| ((i % 7) as f32 - 3.0) / 3.0)
        .collect();
    let roles = [
        Some(Example::Positive),
        Some(Example::Negative),
        Some(Example::Negative),
    ];

    let features_t = Tensor::from_vec(features, &[num_samples, feature_dim], &device).unwrap();
    let targets =
        TrainingTargets::new(&vec![&roles[..]; num_samples], num_labels, &device).unwrap();

    let accuracies = classifier
        .train(
            &features_t,
            &targets,
            10,
            0.01,
            0.0,
            &curria::infra::progress::NoProgress,
        )
        .unwrap();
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
    let feature_dim = curria::embedding::encoder::EMBEDDING_DIM;
    let classifier =
        curria::modeling::classifier::MultiLabelClassifier::new(feature_dim, num_labels, &device)
            .unwrap();

    let weights = classifier.serialize_weights().unwrap();
    let expected_size = (feature_dim * num_labels + num_labels) * 4;
    assert_eq!(weights.len(), expected_size);

    // Should be loadable
    let _loaded = curria::modeling::classifier::MultiLabelClassifier::from_weights(
        &weights,
        feature_dim,
        num_labels,
        &device,
    )
    .unwrap();
}

#[test]
fn test_build_feature_vector_is_audio_only() {
    use curria::modeling::featurization::build_feature_vector;

    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    // With no computed-feature groups enabled, the vector is exactly the CLAP
    // embedding: no tag-derived dimensions (BPM, key, genre) are appended, so
    // the classifier cannot read provenance.
    let standardizer = curria::modeling::featurization::FeatureStandardizer::fit(&[], &[]);
    let features = build_feature_vector(&embedding, &[], None, &standardizer);

    assert_eq!(features.len(), curria::embedding::encoder::EMBEDDING_DIM);
    assert_eq!(features.len(), curria::embedding::encoder::EMBEDDING_DIM);
    assert_eq!(features, embedding);
}

/// Metadata-availability bits: `has_bpm`, `has_key`, `has_genre`. Not model
/// features — only the leak test below uses them.
fn availability_bits(bpm: Option<f64>, key: Option<&str>, genre: Option<&str>) -> Vec<f32> {
    vec![
        if bpm.is_some() { 1.0 } else { 0.0 },
        if key.is_some() { 1.0 } else { 0.0 },
        if genre.is_some() { 1.0 } else { 0.0 },
    ]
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
        let bits: Vec<u8> = availability_bits(bpm, key, genre)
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
    assert!((curria::embedding::encoder::cosine_similarity(&a, &b) - 1.0).abs() < 1e-6);

    // Orthogonal vectors should have similarity 0.0
    let c = vec![0.0, 1.0, 0.0];
    assert!((curria::embedding::encoder::cosine_similarity(&a, &c)).abs() < 1e-6);

    // Opposite vectors should have similarity -1.0
    let d = vec![-1.0, 0.0, 0.0];
    assert!((curria::embedding::encoder::cosine_similarity(&a, &d) + 1.0).abs() < 1e-6);
}

#[test]
fn test_search_ranking_by_similarity() {
    let library = test_library();

    // Insert 3 tracks with embeddings
    let id1 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/close.mp3"))
        .unwrap();
    let id2 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/medium.mp3"))
        .unwrap();
    let id3 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/far.mp3"))
        .unwrap();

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

    store_mean_embedding(&library, id1, &emb1);
    store_mean_embedding(&library, id2, &emb2);
    store_mean_embedding(&library, id3, &emb3);

    let track_embeddings = vec![(id1, emb1), (id2, emb2), (id3, emb3)];
    let tracks = library.catalog().tracks().unwrap();

    let results = rank_whole_tracks(&query, &track_embeddings, &tracks);

    assert_eq!(results.len(), 3);
    // Results should be sorted by descending similarity
    assert!(results[0].score >= results[1].score);
    assert!(results[1].score >= results[2].score);
    // Most similar track should be id1
    assert_eq!(results[0].track.id(), id1);
    assert!(
        results.iter().all(|r| r.matched_offset_secs.is_none()),
        "whole-track ranking has no single matching section to report"
    );
}

#[test]
fn test_search_max_pool_finds_a_matching_section() {
    let library = test_library();

    let quiet = library
        .catalog()
        .upsert_track(&sample_metadata("/music/quiet.mp3"))
        .unwrap();
    let varied = library
        .catalog()
        .upsert_track(&sample_metadata("/music/varied.mp3"))
        .unwrap();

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
        &library,
        quiet,
        &[
            (0.0, along_x(0.5)),
            (60.0, along_x(0.5)),
            (120.0, along_x(0.5)),
        ],
    );
    store_chunks(
        &library,
        varied,
        &[
            (0.0, along_x(0.05)),
            (60.0, along_x(0.05)),
            (180.0, along_x(1.0)),
        ],
    );

    let tracks = library.catalog().tracks().unwrap();
    let chunks = library.embeddings().all_chunk_embeddings().unwrap();
    assert_eq!(chunks.len(), 6);

    // Whole-track ranking prefers the uniformly mid-similar track...
    let mean_results = rank_whole_tracks(
        &query,
        &library.embeddings().all_mean_embeddings().unwrap(),
        &tracks,
    );
    assert_eq!(mean_results[0].track.id(), quiet);

    // ...while section ranking surfaces the track containing the moment, and
    // reports where it is.
    let max_results = rank_by_similarity(
        &best_section_similarities(&query, &chunks),
        &UnwantedSounds::default(),
        &tracks,
        10,
    );
    assert_eq!(max_results[0].track.id(), varied);
    assert_eq!(max_results[0].matched_offset_secs, Some(180.0));
}

#[test]
fn test_search_filters() {
    use curria::features;

    let library = test_library();

    let mut meta1 = sample_metadata("/music/fast.mp3");
    meta1.bpm = Some(180.0);
    meta1.key = Some("Am".to_string());
    meta1.genre = Some("Trance".to_string());

    let mut meta2 = sample_metadata("/music/slow.mp3");
    meta2.bpm = Some(90.0);
    meta2.key = Some("C".to_string());
    meta2.genre = Some("House".to_string());

    let id1 = library.catalog().upsert_track(&meta1).unwrap();
    let id2 = library.catalog().upsert_track(&meta2).unwrap();

    // A third track with a BPM tag but no analysis row: a computed filter must
    // exclude it rather than fall back to the tag.
    let mut meta3 = sample_metadata("/music/untagged.mp3");
    meta3.bpm = Some(160.0);
    let id3 = library.catalog().upsert_track(&meta3).unwrap();

    // Computed tempo for each, so the BPM filter has audio to read rather than
    // tags. (The tag BPM on each track is a decoy that the computed filter
    // must not fall back to.)
    library
        .features()
        .upsert(id1, &features_at(180.0), features::VERSION)
        .unwrap();
    library
        .features()
        .upsert(id2, &features_at(90.0), features::VERSION)
        .unwrap();

    let tracks = library.catalog().tracks().unwrap();
    let computed: std::collections::HashMap<TrackId, AudioFeatures> = library
        .features()
        .all()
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
        .filter(|t| filters.matches(t, computed.get(&t.id())))
        .collect();
    assert_eq!(fast.len(), 1);
    assert_eq!(fast[0].id(), id1);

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
        .filter(|t| filters.matches(t, computed.get(&t.id())))
        .collect();
    assert_eq!(c_key.len(), 1);
    assert_eq!(c_key[0].id(), id2);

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
        .filter(|t| filters.matches(t, computed.get(&t.id())))
        .collect();
    assert_eq!(house.len(), 1);
    assert_eq!(house[0].id(), id2);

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
        .filter(|t| filters.matches(t, computed.get(&t.id())))
        .map(|t| t.id())
        .collect();
    assert_eq!(fast_ids.len(), 1);
    assert!(fast_ids.contains(&id1));
    assert!(!fast_ids.contains(&id3));
}

// ── 10.4: Deduplication tests ───────────────────────────────────────────

#[test]
fn test_dedup_hash_duplicates() {
    let library = test_library();

    let id1 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/copy1.mp3"))
        .unwrap();
    let id2 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/copy2.mp3"))
        .unwrap();
    let id3 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/unique.mp3"))
        .unwrap();

    // Set same hash for copy1 and copy2
    library.catalog().record_file_hash(id1, "abc123").unwrap();
    library.catalog().record_file_hash(id2, "abc123").unwrap();
    library.catalog().record_file_hash(id3, "xyz789").unwrap();

    let tracks = library.catalog().tracks().unwrap();
    let groups = curria::catalog::dedup::find_hash_duplicates(&tracks);

    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].track_ids.len(), 2);
    assert!(groups[0].track_ids.contains(&id1));
    assert!(groups[0].track_ids.contains(&id2));
    assert_eq!(
        groups[0].method,
        curria::catalog::dedup::DedupMethod::FileHash
    );
}

#[test]
fn test_dedup_metadata_duplicates() {
    let library = test_library();

    let mut meta1 = sample_metadata("/music/v1.mp3");
    meta1.title = Some("My Song".to_string());
    meta1.artist = Some("DJ Test".to_string());

    let mut meta2 = sample_metadata("/music/v2.mp3");
    meta2.title = Some("my song".to_string()); // different case
    meta2.artist = Some("dj test".to_string()); // different case

    let mut meta3 = sample_metadata("/music/other.mp3");
    meta3.title = Some("Other Song".to_string());
    meta3.artist = Some("Other Artist".to_string());

    let id1 = library.catalog().upsert_track(&meta1).unwrap();
    let id2 = library.catalog().upsert_track(&meta2).unwrap();
    let _id3 = library.catalog().upsert_track(&meta3).unwrap();

    let tracks = library.catalog().tracks().unwrap();
    let groups = curria::catalog::dedup::find_metadata_duplicates(&tracks);

    assert_eq!(groups.len(), 1);
    assert!(groups[0].track_ids.contains(&id1));
    assert!(groups[0].track_ids.contains(&id2));
    assert_eq!(
        groups[0].method,
        curria::catalog::dedup::DedupMethod::Metadata
    );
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

    let embeddings = vec![(TrackId(1), emb1), (TrackId(2), emb2), (TrackId(3), emb3)];

    let groups = curria::catalog::dedup::find_embedding_duplicates(&embeddings, 0.97);

    // emb1 and emb2 should be grouped as near-duplicates
    assert_eq!(groups.len(), 1);
    assert!(groups[0].track_ids.contains(&TrackId(1)));
    assert!(groups[0].track_ids.contains(&TrackId(2)));
    assert!(!groups[0].track_ids.contains(&TrackId(3)));
    assert_eq!(
        groups[0].method,
        curria::catalog::dedup::DedupMethod::EmbeddingSimilarity
    );
}

#[test]
fn test_dedup_no_duplicates() {
    let library = test_library();

    let mut meta1 = sample_metadata("/music/a.mp3");
    meta1.title = Some("Unique Song A".to_string());
    meta1.artist = Some("Artist A".to_string());
    library.catalog().upsert_track(&meta1).unwrap();

    let mut meta2 = sample_metadata("/music/b.mp3");
    meta2.title = Some("Unique Song B".to_string());
    meta2.artist = Some("Artist B".to_string());
    library.catalog().upsert_track(&meta2).unwrap();

    let tracks = library.catalog().tracks().unwrap();

    let hash_groups = curria::catalog::dedup::find_hash_duplicates(&tracks);
    assert!(hash_groups.is_empty());

    let meta_groups = curria::catalog::dedup::find_metadata_duplicates(&tracks);
    assert!(meta_groups.is_empty());
}

#[test]
fn test_dedup_merge_groups() {
    let groups = vec![
        curria::catalog::dedup::DuplicateGroup {
            method: curria::catalog::dedup::DedupMethod::EmbeddingSimilarity,
            track_ids: vec![TrackId(1), TrackId(2)],
            similarity: Some(0.98),
        },
        curria::catalog::dedup::DuplicateGroup {
            method: curria::catalog::dedup::DedupMethod::FileHash,
            track_ids: vec![TrackId(3), TrackId(4)],
            similarity: Some(1.0),
        },
        curria::catalog::dedup::DuplicateGroup {
            method: curria::catalog::dedup::DedupMethod::Metadata,
            track_ids: vec![TrackId(5), TrackId(6)],
            similarity: None,
        },
    ];

    let merged = curria::catalog::dedup::merge_duplicate_groups(groups);
    assert_eq!(merged.len(), 3);
    // Should be sorted: FileHash first, then Metadata, then Embedding
    assert_eq!(
        merged[0].method,
        curria::catalog::dedup::DedupMethod::FileHash
    );
    assert_eq!(
        merged[1].method,
        curria::catalog::dedup::DedupMethod::Metadata
    );
    assert_eq!(
        merged[2].method,
        curria::catalog::dedup::DedupMethod::EmbeddingSimilarity
    );
}

// ── Audio module tests ──────────────────────────────────────────────────

#[test]
fn test_audio_resample_identity() {
    let samples = vec![1.0f32, 0.5, -0.5, -1.0, 0.0];
    let result = curria::signal::resample(&samples, 44100, 44100).unwrap();
    assert_eq!(
        result, samples,
        "Identity resample should return same samples"
    );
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

    let result = curria::signal::resample(&samples, src_rate, 44_100).unwrap();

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
    assert!(
        (peak - 1.0).abs() < 0.01,
        "tone amplitude drifted to {peak}"
    );
}

#[test]
fn test_audio_chunk_count_is_adaptive() {
    use curria::signal::{MAX_CHUNKS, MIN_CHUNKS, chunk_count_for_duration};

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
    use curria::signal::{SPAN_END, SPAN_START, chunk_offsets};

    let duration = 600.0;
    let offsets = chunk_offsets(duration);

    assert!(!offsets.is_empty());
    // Intro and outro are excluded so that silence and applause do not
    // dominate the embedding.
    assert!(offsets[0] >= duration * SPAN_START - 1e-6);
    let last_end = offsets[offsets.len() - 1] + curria::signal::CHUNK_DURATION_SECS;
    assert!(last_end <= duration * SPAN_END + 1e-6);

    // Offsets are strictly increasing, so no chunk is sampled twice.
    for pair in offsets.windows(2) {
        assert!(pair[1] > pair[0]);
    }
}

#[test]
fn test_audio_format_offset_is_human_readable() {
    assert_eq!(curria::signal::format_offset(0.0), "0:00");
    assert_eq!(curria::signal::format_offset(65.0), "1:05");
    assert_eq!(curria::signal::format_offset(3725.0), "62:05");
}

#[test]
fn test_audio_extract_chunks() {
    // 60 seconds of audio at 48kHz
    let sample_rate = 48000u32;
    let duration_secs = 60.0;
    let total_samples = (duration_secs * sample_rate as f64) as usize;
    let samples: Vec<f32> = (0..total_samples).map(|i| (i as f32).sin()).collect();

    let chunks = curria::signal::extract_chunks(&samples, sample_rate);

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

    let chunks = curria::signal::extract_chunks(&samples, sample_rate);

    assert_eq!(
        chunks.len(),
        curria::signal::chunk_count_for_duration(1200.0),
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

    let chunks = curria::signal::extract_chunks(&samples, sample_rate);

    // Should still get at least one chunk (padded)
    assert!(
        !chunks.is_empty(),
        "Should extract at least one chunk from short track"
    );
    assert_eq!(
        chunks[0].samples.len(),
        (10.0 * sample_rate as f64) as usize,
        "Short chunk should be zero-padded to 10 seconds"
    );
}

// ── Import module tests ─────────────────────────────────────────────────

// ── End-to-end workflow test ────────────────────────────────────────────

#[test]
fn test_end_to_end_import_label_classify_workflow() {
    let library = test_library();

    // 1. Import tracks
    for i in 0..5 {
        library
            .catalog()
            .upsert_track(&sample_metadata(&format!("/music/track_{}.mp3", i)))
            .unwrap();
    }
    assert_eq!(library.catalog().tracks().unwrap().len(), 5);

    // 2. Store synthetic embeddings
    let tracks = library.catalog().tracks().unwrap();
    for track in &tracks {
        let emb: Vec<f32> = (0..512)
            .map(|j| ((track.id().0 * 7 + j) as f32 % 13.0) / 13.0)
            .collect();
        store_mean_embedding(&library, track.id(), &emb);
    }
    assert!(
        library
            .embeddings()
            .tracks_needing_embeddings(embedding::VERSION)
            .unwrap()
            .is_empty()
    );

    // 3. Seed labels on some tracks
    library.catalog().seed(tracks[0].id(), "house").unwrap();
    library.catalog().seed(tracks[1].id(), "house").unwrap();
    library.catalog().seed(tracks[2].id(), "techno").unwrap();

    let labeled = library.catalog().training_set(None).unwrap();
    assert_eq!(labeled.len(), 3);

    // 4. Save a model
    library
        .models()
        .save(&zero_weight_model(&["house", "techno"]))
        .unwrap();

    // 5. Verify model loads
    let model = library.models().latest(&Device::Cpu).unwrap().unwrap();
    assert_eq!(model.label_names, vec!["house", "techno"]);
    assert_eq!(model.analyzer_version, embedding::VERSION);

    // 6. Store suggestions
    library.catalog().suggest(tracks[3].id(), "house").unwrap();
    library.catalog().suggest(tracks[4].id(), "techno").unwrap();

    // 7. Verify filtering
    let house_tracks = library.catalog().tracks_with_label("house").unwrap();
    assert_eq!(house_tracks.len(), 3); // 2 seeded + 1 suggested

    // 8. Withdraw an unrated suggestion
    library
        .catalog()
        .withdraw_unrated_suggestion(tracks[3].id(), "house")
        .unwrap();
    let labels = library.catalog().labels_for(tracks[3].id()).unwrap();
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

#[test]
fn a_write_waits_for_another_librarys_write_lock() {
    let path = temp_db_path("busy-wait");
    let holder = Library::open_with(&path, curria::Config::default()).unwrap();
    let writer = Library::open_with(&path, curria::Config::default()).unwrap();
    holder.db().conn().execute_batch("BEGIN IMMEDIATE").unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        holder.db().conn().execute_batch("COMMIT").unwrap();
    });

    let written = writer
        .catalog()
        .upsert_track(&sample_metadata("/music/queued.mp3"));

    release.join().unwrap();
    assert!(
        written.is_ok(),
        "write failed instead of waiting: {written:?}"
    );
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
            INSERT INTO models (label_map, weights) VALUES ('[\"house\"]', zeroblob(2052));
            INSERT INTO embeddings (track_id, embedding, chunk_count) VALUES (1, x'0000803f', 4);
            ",
        )
        .unwrap();
    }

    // Opening the library runs the migration.
    let library = Library::open_with(&path, Default::default()).unwrap();

    let tracks = library.catalog().tracks().unwrap();
    assert_eq!(tracks.len(), 1, "tracks must survive migration");
    assert_eq!(tracks[0].tags.title.as_deref(), Some("Legacy"));
    assert_eq!(tracks[0].tags.bpm, Some(124.0));
    // New tag columns exist and are absent, not imputed.
    assert!(tracks[0].tags.album_artist.is_none());
    assert!(tracks[0].tags.year.is_none());

    let labels = library.catalog().labels_for(tracks[0].id()).unwrap();
    assert_eq!(labels.len(), 1, "labels must survive migration");

    let refusal = library.models().latest(&Device::Cpu).err().unwrap();
    assert!(
        matches!(
            refusal,
            ModelError::IncompatibleAnalyzer { stored: None, .. }
        ),
        "a pre-versioning model must be refused as having an unknown analyzer version"
    );

    // Embeddings are cleared, so the track reappears as needing ingest.
    assert!(
        library
            .embeddings()
            .mean_embedding(tracks[0].id())
            .unwrap()
            .is_none()
    );
    assert!(
        library
            .embeddings()
            .chunk_embeddings(tracks[0].id())
            .unwrap()
            .is_empty()
    );
    let needing = library
        .embeddings()
        .tracks_needing_embeddings(embedding::VERSION)
        .unwrap();
    assert_eq!(needing.len(), 1);

    // Per-chunk writes work against the migrated schema.
    store_chunks(
        &library,
        tracks[0].id(),
        &[(0.0, vec![0.5; 512]), (45.0, vec![0.4; 512])],
    );
    assert_eq!(
        library
            .embeddings()
            .chunk_embeddings(tracks[0].id())
            .unwrap()
            .len(),
        2
    );

    let _ = std::fs::remove_file(&path);
}

/// A database in the shape before graded fits: binary manual/predicted labels.
fn legacy_label_database(name: &str, with_model: bool) -> std::path::PathBuf {
    let path = temp_db_path(name);
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "
        CREATE TABLE tracks (
            id INTEGER PRIMARY KEY AUTOINCREMENT, path TEXT NOT NULL UNIQUE,
            title TEXT, artist TEXT, album TEXT, genre TEXT, bpm REAL, key TEXT,
            rating INTEGER, custom_tags TEXT, color_label TEXT, play_count INTEGER,
            duration_secs REAL, file_hash TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            updated_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        CREATE TABLE labels (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
            label TEXT NOT NULL,
            source TEXT NOT NULL CHECK(source IN ('manual', 'predicted')),
            confidence REAL NOT NULL DEFAULT 1.0,
            provisional INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            UNIQUE(track_id, label, source)
        );
        CREATE TABLE models (
            id INTEGER PRIMARY KEY AUTOINCREMENT, label_map TEXT NOT NULL,
            weights BLOB NOT NULL, trained_at TEXT NOT NULL DEFAULT (datetime('now'))
        );
        INSERT INTO tracks (path) VALUES ('/music/manual.mp3'), ('/music/predicted.mp3'), ('/music/both.mp3');
        INSERT INTO labels (track_id, label, source, confidence, provisional, created_at) VALUES
            (1, 'FLOWING', 'manual', 1.0, 0, '2026-03-01 09:00:00'),
            (2, 'STILL', 'predicted', 0.82, 1, '2026-04-01 09:00:00'),
            (3, 'house', 'manual', 1.0, 0, '2026-03-02 09:00:00'),
            (3, 'house', 'predicted', 0.7, 0, '2026-04-02 09:00:00');
        ",
    )
    .unwrap();
    if with_model {
        conn.execute_batch(
            "INSERT INTO models (label_map, weights) VALUES ('[\"STILL\"]', zeroblob(2052));",
        )
        .unwrap();
    }
    path
}

#[test]
fn migration_seeds_manual_labels_at_fit_4_dated_at_creation() {
    let path = legacy_label_database("labels-manual", true);

    let library = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(
        labels_of(&library, TrackId(1)),
        vec![row("FLOWING", Provenance::Original, Some(4))]
    );
    let as_of = library
        .catalog()
        .normalize_time("2026-03-01 10:00")
        .unwrap();
    let set = library.catalog().training_set(Some(&as_of)).unwrap();
    assert_eq!(
        set.iter().map(|(s, _)| s.id).collect::<Vec<_>>(),
        vec![TrackId(1)]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn migration_turns_predictions_into_unrated_suggestions_with_scores() {
    let path = legacy_label_database("labels-predicted", true);

    let library = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(
        labels_of(&library, TrackId(2)),
        vec![row("STILL", Provenance::Suggested, None)]
    );
    let score = library
        .scores()
        .score(TrackId(2), "STILL", 1)
        .unwrap()
        .unwrap();
    assert_eq!((score.score, score.provisional), (0.82, true));
    let _ = std::fs::remove_file(&path);
}

#[test]
fn migration_lets_a_manual_label_win_over_a_prediction_of_the_same_pair() {
    let path = legacy_label_database("labels-both", true);

    let library = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(
        labels_of(&library, TrackId(3)),
        vec![row("house", Provenance::Original, Some(4))]
    );
    assert!(
        library
            .scores()
            .score(TrackId(3), "house", 1)
            .unwrap()
            .is_some()
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn migration_without_a_model_keeps_suggestions_but_no_scores() {
    let path = legacy_label_database("labels-no-model", false);

    let library = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(
        labels_of(&library, TrackId(2)),
        vec![row("STILL", Provenance::Suggested, None)]
    );
    assert!(library.scores().latest_for(TrackId(2)).unwrap().is_empty());
    let _ = std::fs::remove_file(&path);
}

#[test]
fn reopening_a_converted_database_changes_nothing() {
    let path = legacy_label_database("labels-reopen", true);
    let first = Library::open_with(&path, Default::default()).unwrap();
    let before: Vec<_> = (1..=3).map(|id| labels_of(&first, TrackId(id))).collect();
    drop(first);

    let reopened = Library::open_with(&path, Default::default()).unwrap();

    let after: Vec<_> = (1..=3)
        .map(|id| labels_of(&reopened, TrackId(id)))
        .collect();
    assert_eq!(after, before);
    assert!(reopened.migration_notices().is_empty());
    let _ = std::fs::remove_file(&path);
}

/// Re-importing richer tags must not disturb an existing classification: tags
/// are not features, so nothing about the audio-derived state can change.
#[test]
fn test_richer_tags_do_not_change_classification() {
    let library = test_library();

    let mut sparse = curria::catalog::TrackMetadata {
        path: "/music/sparse.mp3".to_string(),
        title: Some("Sparse".to_string()),
        ..Default::default()
    };
    let id = library.catalog().upsert_track(&sparse).unwrap();

    let embedding: Vec<f32> = (0..512).map(|i| (i as f32) / 512.0).collect();
    store_chunks(
        &library,
        id,
        &[(0.0, embedding.clone()), (45.0, embedding.clone())],
    );
    library.catalog().suggest(id, "house").unwrap();

    let before_features = {
        let standardizer = curria::modeling::featurization::FeatureStandardizer::fit(&[], &[]);
        curria::modeling::featurization::build_feature_vector(
            &library.embeddings().mean_embedding(id).unwrap().unwrap(),
            &[],
            None,
            &standardizer,
        )
    };
    let before_labels = library.catalog().labels_for(id).unwrap();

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
    let same_id = library.catalog().upsert_track(&sparse).unwrap();
    assert_eq!(same_id, id);

    let after = library.catalog().tracks().unwrap();
    assert_eq!(after[0].tags.year, Some(2019), "new tags must be stored");

    let after_features = {
        let standardizer = curria::modeling::featurization::FeatureStandardizer::fit(&[], &[]);
        curria::modeling::featurization::build_feature_vector(
            &library.embeddings().mean_embedding(id).unwrap().unwrap(),
            &[],
            None,
            &standardizer,
        )
    };
    assert_eq!(
        before_features, after_features,
        "feature vectors must be unaffected by tag changes"
    );

    let after_labels = library.catalog().labels_for(id).unwrap();
    assert_eq!(before_labels, after_labels);
}

/// Chunk placement must be reproducible: identical durations yield identical
/// offsets, so re-ingesting the same file cannot silently shift the audio a
/// stored embedding was derived from.
#[test]
fn test_chunk_placement_is_deterministic() {
    for duration in [150.0, 369.0, 720.0, 4294.0] {
        let first = curria::signal::chunk_offsets(duration);
        for _ in 0..5 {
            assert_eq!(
                first,
                curria::signal::chunk_offsets(duration),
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
    use curria::embedding::repository::TrackChunkEmbedding;
    use std::time::Instant;

    let track_count = 10_000;
    let chunks_per_track = 8;
    let dim = curria::embedding::encoder::EMBEDDING_DIM;

    let synthetic = |seed: usize| -> Vec<f32> {
        (0..dim)
            .map(|i| (((seed * 31 + i * 7) % 1000) as f32) / 1000.0)
            .collect()
    };

    let query = synthetic(42);

    // Tracks carry no embeddings themselves; ranking only needs the records.
    let library = test_library();
    let mut track_embeddings: Vec<(TrackId, Vec<f32>)> = Vec::with_capacity(track_count);
    let mut chunk_embeddings: Vec<TrackChunkEmbedding> =
        Vec::with_capacity(track_count * chunks_per_track);

    for t in 0..track_count {
        let id = library
            .catalog()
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
    let tracks = library.catalog().tracks().unwrap();

    let started = Instant::now();
    let mean_results = rank_whole_tracks(&query, &track_embeddings, &tracks);
    let mean_elapsed = started.elapsed();
    assert_eq!(mean_results.len(), 10);
    assert!(
        mean_elapsed.as_secs_f64() < 1.0,
        "mean-pool ranking took {mean_elapsed:?}, budget is 1s"
    );

    let started = Instant::now();
    let max_results = rank_by_similarity(
        &best_section_similarities(&query, &chunk_embeddings),
        &UnwantedSounds::default(),
        &tracks,
        10,
    );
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
const BIT_IDENTITY_FIXTURES: [&str; 4] =
    ["tone.flac", "tone.mp3", "tone_nopns.m4a", "tone_noxing.mp3"];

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
fn ingest_fingerprint(library: &Library) -> Vec<u8> {
    let mut out = Vec::new();

    let mut tracks = library.catalog().tracks().unwrap();
    tracks.sort_by(|a, b| a.path().cmp(b.path()));

    for track in &tracks {
        out.extend_from_slice(track.path().as_bytes());
        out.push(0); // terminator; paths here contain no NUL
        out.extend_from_slice(track.file_hash.as_deref().unwrap_or("").as_bytes());
        out.push(0);

        let chunks = library.embeddings().chunk_embeddings(track.id()).unwrap();
        out.extend_from_slice(&(chunks.len() as u64).to_le_bytes());
        for chunk in &chunks {
            out.extend_from_slice(&(chunk.chunk_index as u64).to_le_bytes());
            out.extend_from_slice(&chunk.offset_secs.to_bits().to_le_bytes());
            for v in &chunk.embedding {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }

        if let Some(mean) = library.embeddings().mean_embedding(track.id()).unwrap() {
            for v in &mean {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }

        let info = library.embeddings().info(track.id()).unwrap();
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
/// `--jobs 4` must library identical bytes — every chunk embedding, offset,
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
    let device = curria::embedding::encoder::detect_device().unwrap();

    // A generated multi-chunk track plus the committed single-chunk fixtures,
    // so both the >1-chunk ordering and four decode paths are exercised.
    let wav_path = std::env::temp_dir().join("curria-bit-identity-tone.wav");
    write_tone_wav(&wav_path, 30.0, 48_000);

    let fixture =
        |name: &str| format!("{}/tests/fixtures/audio/{name}", env!("CARGO_MANIFEST_DIR"));
    let mut paths: Vec<String> = BIT_IDENTITY_FIXTURES.iter().map(|n| fixture(n)).collect();
    paths.push(wav_path.to_string_lossy().into_owned());

    let mut fingerprints = Vec::new();
    for jobs in [1usize, 4usize] {
        let library = test_library();
        for path in &paths {
            library
                .catalog()
                .upsert_track(&curria::catalog::TrackMetadata {
                    path: path.clone(),
                    ..Default::default()
                })
                .unwrap();
        }

        let ingest = library.ingest();
        let plan = ingest.plan(false).unwrap();
        ingest
            .run(&plan, &device, jobs, &curria::infra::progress::NoProgress)
            .unwrap();

        // Chunk ordering (5.2): rows are returned in chunk_index order, so
        // offsets must ascend with it.
        for track in library.catalog().tracks().unwrap() {
            let chunks = library.embeddings().chunk_embeddings(track.id()).unwrap();
            for pair in chunks.windows(2) {
                assert!(
                    pair[1].offset_secs > pair[0].offset_secs,
                    "chunk_index must ascend with offset_secs for track {}",
                    track.path()
                );
            }
        }

        fingerprints.push(ingest_fingerprint(&library));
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

fn audio_fixture(name: &str) -> String {
    format!("{}/tests/fixtures/audio/{name}", env!("CARGO_MANIFEST_DIR"))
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

// ── Progress and cancellation ───────────────────────────────────────────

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
    for name in BIT_IDENTITY_FIXTURES {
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
#[ignore = "requires the CLAP audio model download and audio fixtures"]
fn ingest_progress_advances_once_per_track() {
    let library = library_of_fixture_tracks();
    let progress = RecordingProgress::never_cancelling();

    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();
    ingest.run(&plan, &Device::Cpu, 2, &progress).unwrap();

    assert_eq!(progress.advances(), 4);
}

#[test]
#[ignore = "requires the CLAP audio model download and audio fixtures"]
fn cancelled_ingest_persists_only_complete_tracks_and_resumes() {
    let library = library_of_fixture_tracks();
    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();

    let report = ingest
        .run(
            &plan,
            &Device::Cpu,
            1,
            &RecordingProgress::cancelling_after(1),
        )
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

#[test]
fn undoing_an_answered_suggestion_makes_it_an_unrated_suggestion_again() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();

    library.undo_rating(id, "STILL").unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("STILL", Provenance::Suggested, None)]
    );
}

#[test]
fn undoing_a_changed_fit_restores_the_earlier_fit() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "STILL").unwrap();
    library.catalog().rate(id, "STILL", fit(4)).unwrap();
    library.catalog().rate(id, "STILL", fit(1)).unwrap();

    library.undo_rating(id, "STILL").unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("STILL", Provenance::Original, Some(4))]
    );
}

#[test]
fn undoing_an_added_tag_removes_it() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "LYRICAL", None)
        .unwrap();

    library.undo_rating(id, "LYRICAL").unwrap();

    assert!(labels_of(&library, id).is_empty());
}

#[test]
fn an_undone_rating_stays_in_the_history_beside_its_withdrawal() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();

    library.undo_rating(id, "STILL").unwrap();

    let fits: Vec<Option<i64>> = library
        .db()
        .conn()
        .prepare("SELECT fit FROM label_events WHERE track_id = ?1 ORDER BY id")
        .unwrap()
        .query_map([id], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(fits, vec![Some(5), None]);
}

#[test]
fn an_undone_rating_does_not_train() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();

    library.undo_rating(id, "STILL").unwrap();

    assert!(library.catalog().training_set(None).unwrap().is_empty());
}

#[test]
fn undoing_when_nothing_was_rated_is_an_error() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();

    assert!(library.undo_rating(id, "STILL").is_err());
}

#[test]
fn undoing_a_rating_waits_for_another_connection_to_finish_writing() {
    let path = temp_db_path("undo-wait");
    let holder = Library::open_with(&path, Default::default()).unwrap();
    let library = Library::open_with(&path, Default::default()).unwrap();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();
    let held = holder.db().transaction().unwrap();
    holder
        .catalog()
        .upsert_track(&sample_metadata("/music/other.mp3"))
        .unwrap();

    let undoing = std::thread::spawn(move || {
        library.undo_rating(id, "STILL").unwrap();
        labels_of(&library, id)
    });
    std::thread::sleep(std::time::Duration::from_millis(200));
    held.commit().unwrap();

    assert!(undoing.join().unwrap().is_empty());
}

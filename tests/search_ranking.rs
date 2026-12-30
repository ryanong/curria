//! Ranking and filtering search results.

mod support;

use curria::catalog::{Track, TrackId};
use curria::features::AudioFeatures;
use curria::search::SearchResult;
use curria::search::ranking::{
    UnwantedSounds, WantedTag, best_section_similarities, rank_by_similarity,
    whole_track_similarities,
};
use support::{features_at, sample_metadata, store_chunks, store_mean_embedding, test_library};

/// The library ranked by whole-track similarity, with nothing unwanted.
fn rank_whole_tracks(
    query: &[f32],
    embeddings: &[(TrackId, Vec<f32>)],
    tracks: &[Track],
) -> Vec<SearchResult> {
    let similarities = whole_track_similarities(query, embeddings);
    rank_by_similarity(
        &similarities,
        &UnwantedSounds::default(),
        &WantedTag::default(),
        tracks,
        10,
    )
}

#[test]
fn test_cosine_similarity() {
    // Identical vectors should have similarity 1.0
    let a = vec![1.0, 0.0, 0.0];
    let b = vec![1.0, 0.0, 0.0];
    assert!((curria::embedding::vectors::cosine_similarity(&a, &b) - 1.0).abs() < 1e-6);

    // Orthogonal vectors should have similarity 0.0
    let c = vec![0.0, 1.0, 0.0];
    assert!((curria::embedding::vectors::cosine_similarity(&a, &c)).abs() < 1e-6);

    // Opposite vectors should have similarity -1.0
    let d = vec![-1.0, 0.0, 0.0];
    assert!((curria::embedding::vectors::cosine_similarity(&a, &d) + 1.0).abs() < 1e-6);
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
        &WantedTag::default(),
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
        .filter(|t| filters.matches(t, computed.get(&t.id()), None))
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
        .filter(|t| filters.matches(t, computed.get(&t.id()), None))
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
        .filter(|t| filters.matches(t, computed.get(&t.id()), None))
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
        .filter(|t| filters.matches(t, computed.get(&t.id()), None))
        .map(|t| t.id())
        .collect();
    assert_eq!(fast_ids.len(), 1);
    assert!(fast_ids.contains(&id1));
    assert!(!fast_ids.contains(&id3));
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
        &WantedTag::default(),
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

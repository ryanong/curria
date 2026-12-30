//! Storing embeddings, and finding the tracks that need new ones.

mod support;

use curria::embedding;
use curria::embedding::ingest_tracks::record_embedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use support::{
    sample_metadata, store_chunks, store_mean_embedding, store_mean_embedding_at, test_library,
};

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

#[test]
fn both_embeddings_of_every_window_and_of_the_song_are_stored() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/two.mp3"))
        .unwrap();
    let window = |chunk_index: usize, embedding: [f32; 2], tagging: [f32; 2]| ChunkEmbedding {
        chunk_index,
        offset_secs: chunk_index as f64 * 45.0,
        embedding: embedding.to_vec(),
        tagging: tagging.to_vec(),
    };
    let song = TrackEmbedding::from_chunks(vec![
        window(0, [1.0, 0.0], [0.0, 6.0]),
        window(1, [1.0, 0.0], [8.0, 0.0]),
    ]);

    record_embedding(library.db(), id, "hash", &song).unwrap();

    let embeddings = library.embeddings();
    let tagging: Vec<Vec<f32>> = embeddings
        .chunk_embeddings(id)
        .unwrap()
        .into_iter()
        .map(|window| window.tagging)
        .collect();
    assert_eq!(tagging, vec![vec![0.0, 6.0], vec![8.0, 0.0]]);
    assert_eq!(embeddings.mean_embedding(id).unwrap(), Some(vec![1.0, 0.0]));
    assert_eq!(embeddings.mean_tagging(id).unwrap(), Some(vec![0.8, 0.6]));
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
        tagging: vec![0.1; embedding::TAGGING_DIM],
    };
    record_embedding(
        library.db(),
        id,
        "h1",
        &TrackEmbedding::from_chunks(vec![original]),
    )
    .unwrap();
    assert_eq!(library.embeddings().chunk_embeddings(id).unwrap().len(), 1);
    assert!(library.embeddings().mean_embedding(id).unwrap().is_some());

    // A write that fails partway through its transaction: two chunks share an
    // index, violating the (track_id, chunk_index) primary key. The delete of
    // the existing row and the file-hash update must roll back with it.
    let chunk_a = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 5.0,
        embedding: vec![0.3; 512],
        tagging: vec![0.1; embedding::TAGGING_DIM],
    };
    let chunk_b = ChunkEmbedding {
        chunk_index: 0, // duplicate index forces the INSERT to fail
        offset_secs: 10.0,
        embedding: vec![0.4; 512],
        tagging: vec![0.1; embedding::TAGGING_DIM],
    };
    let result = record_embedding(
        library.db(),
        id,
        "h2",
        &TrackEmbedding::from_chunks(vec![chunk_a, chunk_b]),
    );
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
            "INSERT INTO embeddings (track_id, chunk_index, offset_secs, embedding, tagging, analyzer_version)
             VALUES (?1, 0, 0.0, x'00000000', x'00000000', ?2)",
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
        tagging: vec![0.1; embedding::TAGGING_DIM],
    }];
    record_embedding(library.db(), id, "h", &TrackEmbedding::from_chunks(rows)).unwrap();
    assert!(library.embeddings().mean_embedding(id).unwrap().is_some());
    assert!(
        library
            .embeddings()
            .tracks_needing_embeddings(embedding::VERSION)
            .unwrap()
            .is_empty()
    );
}

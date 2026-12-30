//! Sound tags in search: excluded by name, and used as the tag filter.
//! Text encoding is stood in for, so these run without the models.

use anyhow::Result;
use curria::Library;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::VERSION;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::search::search_library::{SearchOutcome, SearchReport};
use curria::search::{RankMode, SearchFilters};

/// Axes: tribal drums, piano, warmth.
fn encode(text: &str) -> Result<Vec<f32>> {
    Ok(match text {
        "tribal drums" => vec![1.0, 0.0, 0.0],
        "piano" => vec![0.0, 1.0, 0.0],
        "warm" => vec![0.0, 0.0, 1.0],
        _ => vec![0.577, 0.577, 0.577],
    })
}

fn add_song(library: &Library, name: &str, embedding: [f32; 3]) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        ..Default::default()
    };
    let id = library.catalog().upsert_track(&metadata).unwrap();
    let chunks = vec![ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: embedding.to_vec(),
        tagging: Vec::new(),
    }];
    library
        .embeddings()
        .write(id, &TrackEmbedding::from_chunks(chunks), VERSION)
        .unwrap();
    id
}

fn library_with_drums_saved() -> (Library, TrackId, TrackId) {
    let library = Library::in_memory().unwrap();
    let drummed = add_song(&library, "drummed", [0.8, 0.0, 0.6]);
    let calm = add_song(&library, "calm", [0.0, 0.0, 1.0]);
    library.sound_tags().cache_term_embeddings(&encode).unwrap();
    library.sound_tags().save("tribal drums").unwrap();
    (library, drummed, calm)
}

fn search(library: &Library, query: &str, filters: &SearchFilters) -> Vec<TrackId> {
    let report: SearchReport = library
        .search()
        .run_with_encoding(&encode, query, 10, filters, RankMode::MeanPool)
        .unwrap();
    match report.outcome {
        SearchOutcome::Ranked(hits) => hits.iter().map(|hit| hit.result.track.id()).collect(),
        SearchOutcome::NoEmbeddings | SearchOutcome::UnreadableWords => Vec::new(),
    }
}

#[test]
fn an_unwanted_sound_tag_excludes_its_songs() {
    let (library, _drummed, calm) = library_with_drums_saved();

    let found = search(
        &library,
        "warm -\"Tribal Drums\"",
        &SearchFilters::default(),
    );

    assert_eq!(found, [calm]);
}

#[test]
fn the_tag_filter_searches_within_a_sound_tag() {
    let (library, drummed, _calm) = library_with_drums_saved();
    let filters = SearchFilters {
        label: Some("tribal drums".into()),
        ..Default::default()
    };

    let found = search(&library, "warm", &filters);

    assert_eq!(found, [drummed]);
}

#[test]
fn an_unsaved_vocabulary_term_ranks_lower_without_removing_songs() {
    let library = Library::in_memory().unwrap();
    let keys = add_song(&library, "keys", [0.0, 0.6, 0.8]);
    let calm = add_song(&library, "calm", [0.0, 0.0, 1.0]);
    library.sound_tags().cache_term_embeddings(&encode).unwrap();

    let found = search(&library, "warm -piano", &SearchFilters::default());

    assert_eq!(found, [calm, keys]);
}

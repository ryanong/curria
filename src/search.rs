use std::collections::HashMap;

use crate::embeddings::cosine_similarity;
use crate::store::{TrackChunkEmbedding, TrackRecord};

/// A search result containing a track and its similarity score.
#[derive(Debug)]
pub struct SearchResult {
    pub track: TrackRecord,
    pub score: f32,
    /// Offset of the best-matching chunk, for section-level ranking.
    pub matched_offset_secs: Option<f64>,
}

/// How a track's chunk embeddings are pooled into a single score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankMode {
    /// Cosine similarity against the track-level mean embedding: "is this
    /// track, overall, like the query."
    MeanPool,
    /// Best single-chunk similarity: "does this track contain a moment like
    /// the query."
    MaxPool,
}

/// Rank tracks by cosine similarity to a query embedding.
///
/// Reads track-level mean embeddings only, so no per-chunk rows are loaded.
///
/// Returns the top `limit` results sorted by descending similarity.
pub fn rank_by_similarity(
    query_embedding: &[f32],
    track_embeddings: &[(i64, Vec<f32>)],
    tracks: &[TrackRecord],
    limit: usize,
) -> Vec<SearchResult> {
    let scored: Vec<(i64, f32, Option<f64>)> = track_embeddings
        .iter()
        .map(|(id, emb)| (*id, cosine_similarity(query_embedding, emb), None))
        .collect();

    collect_top(scored, tracks, limit)
}

/// Rank tracks by the maximum cosine similarity achieved by any one of their
/// chunk embeddings, reporting the offset of the chunk that matched.
pub fn rank_by_max_pool(
    query_embedding: &[f32],
    chunk_embeddings: &[TrackChunkEmbedding],
    tracks: &[TrackRecord],
    limit: usize,
) -> Vec<SearchResult> {
    let mut best: HashMap<i64, (f32, f64)> = HashMap::new();

    for chunk in chunk_embeddings {
        let score = cosine_similarity(query_embedding, &chunk.embedding);
        let entry = best.entry(chunk.track_id).or_insert((f32::MIN, chunk.offset_secs));
        if score > entry.0 {
            *entry = (score, chunk.offset_secs);
        }
    }

    let scored: Vec<(i64, f32, Option<f64>)> = best
        .into_iter()
        .map(|(id, (score, offset))| (id, score, Some(offset)))
        .collect();

    collect_top(scored, tracks, limit)
}

fn collect_top(
    mut scored: Vec<(i64, f32, Option<f64>)>,
    tracks: &[TrackRecord],
    limit: usize,
) -> Vec<SearchResult> {
    // Sort by similarity descending, breaking ties on id so ordering is stable.
    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });

    scored
        .into_iter()
        .take(limit)
        .filter_map(|(id, score, matched_offset_secs)| {
            tracks.iter().find(|t| t.id == id).map(|track| SearchResult {
                track: track.clone(),
                score,
                matched_offset_secs,
            })
        })
        .collect()
}

/// Filter tracks by metadata criteria.
///
/// These are tag-derived values used for filtering and display only; the
/// filtering-precedence rule between tag and computed values takes effect when
/// computed features arrive.
pub struct SearchFilters {
    pub label: Option<String>,
    pub bpm_min: Option<f64>,
    pub bpm_max: Option<f64>,
    pub key: Option<String>,
    pub genre: Option<String>,
}

impl SearchFilters {
    pub fn matches(&self, track: &TrackRecord) -> bool {
        if let Some(ref bpm_min) = self.bpm_min {
            if track.bpm.is_none_or(|bpm| bpm < *bpm_min) {
                return false;
            }
        }

        if let Some(ref bpm_max) = self.bpm_max {
            if track.bpm.is_none_or(|bpm| bpm > *bpm_max) {
                return false;
            }
        }

        if let Some(ref key_filter) = self.key {
            if track.key.as_deref().is_none_or(|k| {
                k.to_uppercase() != key_filter.to_uppercase()
            }) {
                return false;
            }
        }

        if let Some(ref genre_filter) = self.genre {
            if track.genre.as_deref().is_none_or(|g| {
                !g.to_lowercase().contains(&genre_filter.to_lowercase())
            }) {
                return false;
            }
        }

        true
    }
}

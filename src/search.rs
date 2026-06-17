use crate::embeddings::cosine_similarity;
use crate::store::TrackRecord;

/// A search result containing a track and its similarity score.
#[derive(Debug)]
pub struct SearchResult {
    pub track: TrackRecord,
    pub score: f32,
}

/// Rank tracks by cosine similarity to a query embedding.
///
/// Returns the top `limit` results sorted by descending similarity.
pub fn rank_by_similarity(
    query_embedding: &[f32],
    track_embeddings: &[(i64, Vec<f32>)],
    tracks: &[TrackRecord],
    limit: usize,
) -> Vec<SearchResult> {
    let mut scored: Vec<(i64, f32)> = track_embeddings
        .iter()
        .map(|(id, emb)| (*id, cosine_similarity(query_embedding, emb)))
        .collect();

    // Sort by similarity descending
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    scored
        .into_iter()
        .take(limit)
        .filter_map(|(id, score)| {
            tracks
                .iter()
                .find(|t| t.id == id)
                .map(|track| SearchResult {
                    track: track.clone(),
                    score,
                })
        })
        .collect()
}

/// Filter tracks by metadata criteria.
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

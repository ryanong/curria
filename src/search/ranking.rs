//! Ranking tracks by how much they sound like the wanted words, less how much
//! they sound like the unwanted ones.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::catalog::{Track, TrackId};
use crate::embedding::repository::TrackChunkEmbedding;
use crate::embedding::vectors::cosine_similarity;
use crate::search::SearchResult;

/// How much an unwanted sound counts against a track, relative to the wanted
/// words. Chosen by comparing top results; see the add-negative-search design.
const UNWANTED_WEIGHT: f32 = 0.5;

/// How similar one track is to a text.
#[derive(Debug, Clone, PartialEq)]
pub struct Similarity {
    pub track_id: TrackId,
    pub score: f32,
    /// Offset of the best-matching chunk, for section-level similarity.
    pub matched_offset_secs: Option<f64>,
}

/// Each track's similarity as a whole, from its track-level mean embedding.
pub fn whole_track_similarities(
    text_embedding: &[f32],
    track_embeddings: &[(TrackId, Vec<f32>)],
) -> Vec<Similarity> {
    track_embeddings
        .iter()
        .map(|(track_id, embedding)| Similarity {
            track_id: *track_id,
            score: cosine_similarity(text_embedding, embedding),
            matched_offset_secs: None,
        })
        .collect()
}

/// Each track's similarity at its best-matching chunk, with that chunk's offset.
pub fn best_section_similarities(
    text_embedding: &[f32],
    chunk_embeddings: &[TrackChunkEmbedding],
) -> Vec<Similarity> {
    let mut best: BTreeMap<TrackId, (f32, f64)> = BTreeMap::new();
    for chunk in chunk_embeddings {
        let score = cosine_similarity(text_embedding, &chunk.embedding);
        let entry = best
            .entry(chunk.track_id)
            .or_insert((f32::MIN, chunk.offset_secs));
        if score > entry.0 {
            *entry = (score, chunk.offset_secs);
        }
    }

    best.into_iter()
        .map(|(track_id, (score, offset))| Similarity {
            track_id,
            score,
            matched_offset_secs: Some(offset),
        })
        .collect()
}

/// How strongly each track in the library has the unwanted sounds: its
/// standardized similarity to the one it resembles most.
#[derive(Debug, Default)]
pub struct UnwantedSounds {
    strongest: HashMap<TrackId, f32>,
}

impl UnwantedSounds {
    /// Combine the library's similarities to each unwanted sound.
    pub fn from_similarities(sounds: &[Vec<Similarity>]) -> Self {
        let mut strongest = HashMap::new();
        for similarities in sounds {
            for (similarity, score) in similarities.iter().zip(standardized(similarities)) {
                let entry = strongest.entry(similarity.track_id).or_insert(score);
                *entry = entry.max(score);
            }
        }
        Self { strongest }
    }

    fn is_empty(&self) -> bool {
        self.strongest.is_empty()
    }
}

/// How far a track belongs to the tag the wanted words name, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Belonging {
    Fully,
    Partly,
    NotKnown,
}

/// The tracks of the tag the wanted words name; none when they name no tag.
#[derive(Debug, Default)]
pub struct WantedTag {
    pub fully: HashSet<TrackId>,
    pub partly: HashSet<TrackId>,
}

impl WantedTag {
    fn belonging(&self, track_id: TrackId) -> Belonging {
        if self.fully.contains(&track_id) {
            Belonging::Fully
        } else if self.partly.contains(&track_id) {
            Belonging::Partly
        } else {
            Belonging::NotKnown
        }
    }
}

/// The top `limit` of `tracks`: those of the wanted tag first, then most
/// similar first, with unwanted sounds counted against them.
///
/// `similarities` must cover the whole library rather than only `tracks`:
/// scores are standardized over it, so that filters do not change how strongly
/// an unwanted sound counts.
pub fn rank_by_similarity(
    similarities: &[Similarity],
    unwanted: &UnwantedSounds,
    wanted_tag: &WantedTag,
    tracks: &[Track],
    limit: usize,
) -> Vec<SearchResult> {
    let ranked = similarities
        .iter()
        .zip(ranking_scores(similarities, unwanted))
        .map(|(similarity, ranking_score)| Ranked {
            track_id: similarity.track_id,
            belonging: wanted_tag.belonging(similarity.track_id),
            ranking_score,
            shown_score: Some(similarity.score),
            matched_offset_secs: similarity.matched_offset_secs,
        })
        .collect();
    top_results(ranked, tracks, limit)
}

/// The top `limit` of `tracks`, least like the unwanted sounds first. There
/// are no wanted words to show a similarity to.
pub fn rank_by_least_unwanted(
    unwanted: &UnwantedSounds,
    tracks: &[Track],
    limit: usize,
) -> Vec<SearchResult> {
    let ranked = unwanted
        .strongest
        .iter()
        .map(|(&track_id, &score)| Ranked {
            track_id,
            belonging: Belonging::NotKnown,
            ranking_score: -score,
            shown_score: None,
            matched_offset_secs: None,
        })
        .collect();
    top_results(ranked, tracks, limit)
}

struct Ranked {
    track_id: TrackId,
    belonging: Belonging,
    ranking_score: f32,
    shown_score: Option<f32>,
    matched_offset_secs: Option<f64>,
}

fn ranking_scores(similarities: &[Similarity], unwanted: &UnwantedSounds) -> Vec<f32> {
    if unwanted.is_empty() {
        return similarities
            .iter()
            .map(|similarity| similarity.score)
            .collect();
    }
    similarities
        .iter()
        .zip(standardized(similarities))
        // Chunk and track-level embeddings are written together, so every
        // track with a similarity has an unwanted score.
        .map(|(similarity, score)| {
            score - UNWANTED_WEIGHT * unwanted.strongest[&similarity.track_id]
        })
        .collect()
}

/// Scores as standard deviations from their mean, so that similarities to
/// different texts can be compared. All zero when the scores do not vary.
fn standardized(similarities: &[Similarity]) -> Vec<f32> {
    let count = similarities.len() as f32;
    let mean = similarities.iter().map(|s| s.score).sum::<f32>() / count;
    let variance = similarities
        .iter()
        .map(|s| (s.score - mean).powi(2))
        .sum::<f32>()
        / count;
    let deviation = variance.sqrt();
    if deviation <= f32::EPSILON {
        return vec![0.0; similarities.len()];
    }
    similarities
        .iter()
        .map(|s| (s.score - mean) / deviation)
        .collect()
}

fn top_results(ranked: Vec<Ranked>, tracks: &[Track], limit: usize) -> Vec<SearchResult> {
    let tracks: HashMap<TrackId, &Track> = tracks.iter().map(|track| (track.id(), track)).collect();
    let mut ranked: Vec<_> = ranked
        .into_iter()
        .filter(|entry| tracks.contains_key(&entry.track_id))
        .collect();

    // Ties break on id so ordering is stable.
    ranked.sort_by(|a, b| {
        a.belonging
            .cmp(&b.belonging)
            .then(b.ranking_score.total_cmp(&a.ranking_score))
            .then(a.track_id.cmp(&b.track_id))
    });

    ranked
        .into_iter()
        .take(limit)
        .map(|entry| SearchResult {
            track: tracks[&entry.track_id].clone(),
            score: entry.shown_score,
            matched_offset_secs: entry.matched_offset_secs,
        })
        .collect()
}

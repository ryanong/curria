//! Suggest tracks to label next for a label, ranked by embedding similarity to
//! its positive examples (fit 4 or 5).
//!
//! Deliberately independent of any trained model and of the label's own
//! readiness: it is the escape route the readiness gate must never block.

use std::collections::{HashMap, HashSet};

use anyhow::{Result, bail};

use crate::catalog::song_key::SongKey;
use crate::catalog::{CatalogRepository, LabelRepository, TrackId};
use crate::embedding::repository::EmbeddingRepository;
use crate::embedding::vectors::{centroid, cosine_similarity};
use crate::infra::db::Db;

/// How many candidates are suggested.
pub const SUGGESTION_LIMIT: usize = 20;

/// Ranked candidates for one label.
#[derive(Debug, Clone)]
pub struct Suggestions {
    /// Positive examples of the label that have embeddings, which the ranking
    /// is measured against.
    pub labeled_examples: usize,
    /// `(track, similarity)`, most similar first.
    pub candidates: Vec<(TrackId, f32)>,
}

pub struct SuggestCandidates<'a> {
    db: &'a Db,
}

impl<'a> SuggestCandidates<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Candidates are every track nobody has rated for `label`. Other labels
    /// and unrated suggestions are irrelevant: a suggestion is a guess, and a
    /// guess must never seed the centroid the user is about to rate against,
    /// nor hide a track from them. The centroid is the positive fits only.
    pub fn run(&self, label: &str) -> Result<Suggestions> {
        let mut suggestions = self.rank_all(label)?;
        suggestions.candidates.truncate(SUGGESTION_LIMIT);
        Ok(suggestions)
    }

    /// Up to `limit` candidates that are different songs. Copies of one song
    /// are offered once, as the closest copy, and not at all when the user has
    /// rated any of them for `label`.
    pub fn one_per_song(&self, label: &str, limit: usize) -> Result<Suggestions> {
        let catalog = CatalogRepository::new(self.db.conn());
        let songs = catalog.song_keys()?;
        let mut spoken_for = rated_songs(&catalog, &songs, label)?;

        let mut suggestions = self.rank_all(label)?;
        suggestions.candidates.retain(|(id, _)| {
            songs
                .get(id)
                .is_some_and(|song| spoken_for.insert(song.clone()))
        });
        suggestions.candidates.truncate(limit);
        Ok(suggestions)
    }

    fn rank_all(&self, label: &str) -> Result<Suggestions> {
        let catalog = CatalogRepository::new(self.db.conn());
        let labels = LabelRepository::new(self.db.conn());
        let embeddings = EmbeddingRepository::new(self.db.conn());

        let mut labeled_embeddings = Vec::new();
        for (source, examples) in labels.training_set(None)? {
            if !examples.positives.iter().any(|l| l == label) {
                continue;
            }
            if let Some(e) = embeddings.mean_embedding(source.id)? {
                labeled_embeddings.push(e);
            }
        }
        if labeled_embeddings.is_empty() {
            bail!(
                "No songs tagged '{label}' have been listened to yet. Tag some songs, or update \
                 the library, first."
            );
        }

        let shown = catalog.shown_ids()?;
        let mut unrated = catalog.tracks_without_fit(label)?;
        unrated.retain(|source| shown.contains(&source.id));
        let mut candidates = Vec::new();
        for source in unrated {
            if let Some(e) = embeddings.mean_embedding(source.id)? {
                candidates.push((source.id, e));
            }
        }

        Ok(Suggestions {
            labeled_examples: labeled_embeddings.len(),
            candidates: suggest_candidates(&labeled_embeddings, &candidates, candidates.len()),
        })
    }
}

/// Rank unlabeled candidate tracks by embedding similarity to a label's
/// existing labeled examples (design D5/D6).
///
/// Returns `(track_id, similarity)` sorted by descending similarity, at most
/// `limit` entries. This path needs no trained model and does not require the
/// label to be ready — it is the escape route the gate must never block.
fn suggest_candidates(
    labeled_embeddings: &[Vec<f32>],
    candidates: &[(TrackId, Vec<f32>)],
    limit: usize,
) -> Vec<(TrackId, f32)> {
    if labeled_embeddings.is_empty() || candidates.is_empty() {
        return Vec::new();
    }
    let label_centroid = centroid(labeled_embeddings);
    let mut scored: Vec<(TrackId, f32)> = candidates
        .iter()
        .map(|(id, e)| (*id, cosine_similarity(&label_centroid, e)))
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(limit.min(scored.len()));
    scored
}

fn rated_songs(
    catalog: &CatalogRepository,
    songs: &HashMap<TrackId, SongKey>,
    label: &str,
) -> Result<HashSet<SongKey>> {
    let unrated: HashSet<TrackId> = catalog
        .tracks_without_fit(label)?
        .iter()
        .map(|source| source.id)
        .collect();
    Ok(catalog
        .audio_sources()?
        .iter()
        .filter(|source| !unrated.contains(&source.id))
        .filter_map(|source| songs.get(&source.id).cloned())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;
    use crate::catalog::{Fit, TrackMetadata};
    use crate::embedding::VERSION;
    use crate::embedding::repository::{ChunkEmbedding, TrackEmbedding};

    /// A song whose sound is further from the example the larger `distance` is.
    fn add_song(library: &Library, path: &str, title: &str, distance: f32) -> TrackId {
        let metadata = TrackMetadata {
            path: path.into(),
            title: Some(title.into()),
            ..TrackMetadata::default()
        };
        let track = library.catalog().upsert_track(&metadata).unwrap();
        let mut embedding = vec![0.0; 512];
        embedding[0] = 1.0;
        embedding[1] = distance;
        let chunk = ChunkEmbedding {
            chunk_index: 0,
            offset_secs: 0.0,
            embedding,
            tagging: Vec::new(),
        };
        library
            .embeddings()
            .write(track, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
            .unwrap();
        track
    }

    fn rate(library: &Library, track: TrackId, fit: u8) {
        library
            .labels()
            .assign(track, "STILL", Fit::new(fit).unwrap())
            .unwrap();
    }

    fn offered(library: &Library, limit: usize) -> Vec<TrackId> {
        let suggestions = library
            .suggest_candidates()
            .one_per_song("STILL", limit)
            .unwrap();
        suggestions
            .candidates
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    #[test]
    fn copies_of_a_song_are_offered_once_as_the_closest_copy() {
        let library = Library::in_memory().unwrap();
        rate(
            &library,
            add_song(&library, "/example.mp3", "Example", 0.0),
            5,
        );
        add_song(&library, "/song.m4a", "Song", 0.3);
        let closest = add_song(&library, "/song.mp3", "Song", 0.1);
        let other = add_song(&library, "/other.mp3", "Other", 0.5);

        assert_eq!(offered(&library, 10), vec![closest, other]);
    }

    #[test]
    fn a_copy_of_a_song_already_rated_is_not_offered() {
        let library = Library::in_memory().unwrap();
        rate(
            &library,
            add_song(&library, "/example.mp3", "Example", 0.0),
            5,
        );
        add_song(&library, "/example.m4a", "Example", 0.0);
        let other = add_song(&library, "/other.mp3", "Other", 0.5);

        assert_eq!(offered(&library, 10), vec![other]);
    }

    #[test]
    fn many_copies_do_not_use_up_the_limit() {
        let library = Library::in_memory().unwrap();
        rate(
            &library,
            add_song(&library, "/example.mp3", "Example", 0.0),
            5,
        );
        for copy in 0..30 {
            add_song(&library, &format!("/copy {copy}.mp3"), "Song", 0.1);
        }
        add_song(&library, "/other.mp3", "Other", 0.5);

        assert_eq!(offered(&library, 2).len(), 2);
    }

    #[test]
    fn candidates_are_ranked_by_similarity_to_labeled_examples() {
        // Labeled examples near +x. Candidates near +x (close), near +y
        // (mid), and near -x (far) must come back in that order, purely from
        // embedding similarity — no classifier is involved (task 9.2).
        let labeled = vec![vec![0.99f32, 0.01]];
        let candidates = vec![
            (TrackId(2), vec![-0.99f32, 0.01]),
            (TrackId(1), vec![0.01f32, 0.99]),
            (TrackId(3), vec![0.98f32, 0.02]),
        ];

        let ranked = suggest_candidates(&labeled, &candidates, 10);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].0, TrackId(3), "nearest candidate first");
        assert_eq!(ranked[1].0, TrackId(1));
        assert_eq!(ranked[2].0, TrackId(2));
        assert!(
            ranked[0].1 > ranked[2].1,
            "similarity must fall with distance"
        );

        // An empty side degrades to nothing rather than panicking.
        assert!(suggest_candidates(&[], &candidates, 10).is_empty());
        assert!(suggest_candidates(&labeled, &[], 10).is_empty());
    }
}

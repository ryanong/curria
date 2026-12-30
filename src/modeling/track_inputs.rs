//! Everything the classifier reads about one track, loaded only when all of
//! it is stored at the versions this build uses.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashSet;

use crate::catalog::{AudioSource, TrackId};
use crate::embedding;
use crate::embedding::repository::EmbeddingRepository;
use crate::features::repository::FeatureRepository;
use crate::features::{self, AudioFeatures};

/// The ingredients of one track's feature vector.
#[derive(Debug, Clone)]
pub struct TrackInputs {
    pub matching: Vec<f32>,
    pub tagging: Vec<f32>,
    pub computed: AudioFeatures,
}

/// What a track has to gain before the classifier can read it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MissingInput {
    /// Current embeddings: run ingest.
    Embedding,
    /// Current computed features: run analyze.
    Features,
}

/// Reads tracks' classifier inputs over a borrowed connection.
pub struct TrackInputReader<'a> {
    embeddings: EmbeddingRepository<'a>,
    features: FeatureRepository<'a>,
    without_current_embeddings: HashSet<TrackId>,
    without_current_features: HashSet<TrackId>,
}

impl<'a> TrackInputReader<'a> {
    pub fn new(conn: &'a Connection) -> Result<Self> {
        let embeddings = EmbeddingRepository::new(conn);
        let features = FeatureRepository::new(conn);
        Ok(Self {
            without_current_embeddings: ids(
                embeddings.tracks_needing_embeddings(embedding::VERSION)?
            ),
            without_current_features: ids(features.tracks_needing_features(features::VERSION)?),
            embeddings,
            features,
        })
    }

    /// A track's inputs, or the first one it is missing.
    pub fn read(&self, track: TrackId) -> Result<Result<TrackInputs, MissingInput>> {
        if self.without_current_embeddings.contains(&track) {
            return Ok(Err(MissingInput::Embedding));
        }
        let matching = self.embeddings.mean_embedding(track)?;
        let tagging = self.embeddings.mean_tagging(track)?;
        let (Some(matching), Some(tagging)) = (matching, tagging) else {
            return Ok(Err(MissingInput::Embedding));
        };

        if self.without_current_features.contains(&track) {
            return Ok(Err(MissingInput::Features));
        }
        let Some(computed) = self.features.get(track)? else {
            return Ok(Err(MissingInput::Features));
        };
        Ok(Ok(TrackInputs {
            matching,
            tagging,
            computed,
        }))
    }
}

fn ids(tracks: Vec<AudioSource>) -> HashSet<TrackId> {
    tracks.into_iter().map(|t| t.id).collect()
}

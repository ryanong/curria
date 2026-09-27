//! Suggest tracks to label next for a label, ranked by embedding similarity to
//! its existing manual examples.
//!
//! Deliberately independent of any trained model and of the label's own
//! readiness: it is the escape route the readiness gate must never block.

use anyhow::{Result, bail};

use crate::catalog::{CatalogRepository, TrackId};
use crate::embedding::repository::EmbeddingRepository;
use crate::infra::db::Db;
use crate::modeling::readiness::suggest_candidates;

/// How many candidates are suggested.
pub const SUGGESTION_LIMIT: usize = 20;

/// Ranked candidates for one label.
#[derive(Debug, Clone)]
pub struct Suggestions {
    /// Manual examples of the label that have embeddings, which the ranking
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

    /// Candidates are every track that does not carry `label` manually. Other
    /// labels and any predictions are irrelevant: a predicted label is a
    /// guess, and a guess must never seed the centroid the user is about to
    /// label against, nor hide a track from them.
    pub fn run(&self, label: &str) -> Result<Suggestions> {
        let catalog = CatalogRepository::new(self.db.conn());
        let embeddings = EmbeddingRepository::new(self.db.conn());

        let mut labeled_embeddings = Vec::new();
        for (source, labels) in catalog.manual_training_set()? {
            if !labels.iter().any(|l| l == label) {
                continue;
            }
            if let Some(e) = embeddings.mean_embedding(source.id)? {
                labeled_embeddings.push(e);
            }
        }
        if labeled_embeddings.is_empty() {
            bail!(
                "No labeled examples of '{label}' have embeddings. Label some tracks (or run \
                 'curria ingest' on them) first."
            );
        }

        let mut candidates = Vec::new();
        for source in catalog.tracks_without_manual_label(label)? {
            if let Some(e) = embeddings.mean_embedding(source.id)? {
                candidates.push((source.id, e));
            }
        }

        Ok(Suggestions {
            labeled_examples: labeled_embeddings.len(),
            candidates: suggest_candidates(&labeled_embeddings, &candidates, SUGGESTION_LIMIT),
        })
    }
}

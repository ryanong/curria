//! Semantic search: rank the library against a natural-language query.

use anyhow::Result;
use std::collections::{HashMap, HashSet};

use crate::catalog::{CatalogRepository, Track, TrackId};
use crate::embedding::encoder::{ClapTextEncoder, describe_device, detect_device};
use crate::embedding::repository::EmbeddingRepository;
use crate::features::AudioFeatures;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::search::{RankMode, SearchFilters, SearchResult, rank_by_max_pool, rank_by_similarity};

/// One ranked match, with what a client needs to show it.
#[derive(Debug)]
pub struct SearchHit {
    pub result: SearchResult,
    /// The track's computed features, when it has been analysed.
    pub computed: Option<AudioFeatures>,
    /// Every label the track carries, each name once.
    pub labels: Vec<String>,
    /// Mean pairwise similarity between the track's chunks; `None` where
    /// undefined.
    pub homogeneity: Option<f32>,
}

/// What a search found.
#[derive(Debug)]
pub enum SearchOutcome {
    /// No stored embeddings survived the filters for this ranking mode.
    NoEmbeddings,
    Ranked(Vec<SearchHit>),
}

/// What a search found, and how the session was set up.
#[derive(Debug)]
pub struct SearchReport {
    /// Where the classifier head and text encoder run, and any session
    /// fallbacks.
    pub notes: Vec<String>,
    pub outcome: SearchOutcome,
}

pub struct SearchLibrary<'a> {
    db: &'a Db,
}

impl<'a> SearchLibrary<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// The top `limit` tracks matching `filters`, ranked against `query`.
    ///
    /// Computed features are used for filtering whatever their version:
    /// search does not gate on version the way training does, since a stale
    /// feature is still a measurement.
    pub fn run(
        &self,
        query: &str,
        limit: usize,
        filters: &SearchFilters,
        mode: RankMode,
    ) -> Result<SearchReport> {
        let device = detect_device()?;
        let text_encoder = ClapTextEncoder::new(&device)?;
        let mut report = self.run_with_encoder(&text_encoder, query, limit, filters, mode)?;
        report.notes.insert(0, describe_device(&device).to_string());
        Ok(report)
    }

    /// As [`run`](Self::run), with a text encoder the caller has already
    /// loaded. Loading takes seconds, so a client that searches repeatedly
    /// keeps one encoder and passes it to every search.
    pub fn run_with_encoder(
        &self,
        text_encoder: &ClapTextEncoder,
        query: &str,
        limit: usize,
        filters: &SearchFilters,
        mode: RankMode,
    ) -> Result<SearchReport> {
        let notes = text_encoder.notes().to_vec();
        let query_embedding = text_encoder.encode_text(query)?;

        let catalog = CatalogRepository::new(self.db.conn());
        let embeddings = EmbeddingRepository::new(self.db.conn());
        let mut computed: HashMap<TrackId, AudioFeatures> = FeatureRepository::new(self.db.conn())
            .all()?
            .into_iter()
            .map(|(id, _version, features)| (id, features))
            .collect();

        let candidates: Vec<Track> = match &filters.label {
            Some(label) => catalog.tracks_with_label(label)?,
            None => catalog.tracks()?,
        }
        .into_iter()
        .filter(|t| filters.matches(t, computed.get(&t.id())))
        .collect();
        let candidate_ids: HashSet<TrackId> = candidates.iter().map(Track::id).collect();

        let results = match mode {
            RankMode::MeanPool => {
                // Track-level means only: no per-chunk rows are read.
                let means: Vec<_> = embeddings
                    .all_mean_embeddings()?
                    .into_iter()
                    .filter(|(id, _)| candidate_ids.contains(id))
                    .collect();
                if means.is_empty() {
                    return Ok(no_embeddings(notes));
                }
                rank_by_similarity(&query_embedding, &means, &candidates, limit)
            }
            RankMode::MaxPool => {
                let chunks: Vec<_> = embeddings
                    .all_chunk_embeddings()?
                    .into_iter()
                    .filter(|c| candidate_ids.contains(&c.track_id))
                    .collect();
                if chunks.is_empty() {
                    return Ok(no_embeddings(notes));
                }
                rank_by_max_pool(&query_embedding, &chunks, &candidates, limit)
            }
        };

        let hits = results
            .into_iter()
            .map(|result| {
                let id = result.track.id();
                Ok(SearchHit {
                    labels: belonging_label_names(&catalog, id)?,
                    homogeneity: embeddings.info(id)?.and_then(|info| info.homogeneity),
                    computed: computed.remove(&id),
                    result,
                })
            })
            .collect::<Result<_>>()?;

        Ok(SearchReport {
            notes,
            outcome: SearchOutcome::Ranked(hits),
        })
    }
}

fn no_embeddings(notes: Vec<String>) -> SearchReport {
    SearchReport {
        notes,
        outcome: SearchOutcome::NoEmbeddings,
    }
}

/// The names of the labels a track belongs to: positive fits and unrated
/// suggestions, never a label the user judged it not to fit.
fn belonging_label_names(catalog: &CatalogRepository, id: TrackId) -> Result<Vec<String>> {
    Ok(catalog
        .labels_for(id)?
        .into_iter()
        .filter(|label| label.belongs())
        .map(|label| label.name)
        .collect())
}

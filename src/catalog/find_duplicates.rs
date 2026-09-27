//! Detect duplicate tracks by file hash, by tag fingerprint, and by embedding
//! similarity.

use anyhow::Result;

use crate::catalog::dedup::{
    DuplicateGroup, find_embedding_duplicates, find_hash_duplicates, find_metadata_duplicates,
    merge_duplicate_groups,
};
use crate::catalog::{CatalogRepository, Track, TrackId};
use crate::embedding::repository::EmbeddingRepository;
use crate::infra::db::Db;

/// The duplicate groups found, and the tracks they refer to.
#[derive(Debug)]
pub struct DuplicateReport {
    /// Every track scanned.
    pub tracks: Vec<Track>,
    pub groups: Vec<DuplicateGroup>,
}

impl DuplicateReport {
    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id() == id)
    }
}

pub struct FindDuplicates<'a> {
    db: &'a Db,
}

impl<'a> FindDuplicates<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Tracks whose mean embeddings are at least `similarity_threshold`
    /// cosine-similar count as near-duplicates.
    pub fn run(&self, similarity_threshold: f32) -> Result<DuplicateReport> {
        let tracks = CatalogRepository::new(self.db.conn()).tracks()?;
        if tracks.is_empty() {
            return Ok(DuplicateReport {
                tracks,
                groups: Vec::new(),
            });
        }

        let embeddings = EmbeddingRepository::new(self.db.conn()).all_mean_embeddings()?;
        let mut groups = find_hash_duplicates(&tracks);
        groups.extend(find_metadata_duplicates(&tracks));
        groups.extend(find_embedding_duplicates(&embeddings, similarity_threshold));

        Ok(DuplicateReport {
            tracks,
            groups: merge_duplicate_groups(groups),
        })
    }
}

//! Hidden songs keep their results only while those are current: once a
//! version goes up, their old results are deleted. Tags, set places, sound
//! tags and fingerprints stay, so a song that comes back can still be matched.

use anyhow::Result;

use crate::infra::db::Db;
use crate::{embedding, features};

/// Each result table, its version column and the current version.
fn stale_results() -> [(&'static str, &'static str, i64); 5] {
    [
        ("audio_features", "analyzer_version", features::VERSION),
        ("intensity_curves", "version", features::INTENSITY_VERSION),
        ("embeddings", "analyzer_version", embedding::VERSION),
        ("track_embeddings", "analyzer_version", embedding::VERSION),
        (
            "muq_track_embeddings",
            "muq_version",
            embedding::MUQ_VERSION,
        ),
    ]
}

pub struct CleanHiddenResults<'a> {
    db: &'a Db,
}

impl<'a> CleanHiddenResults<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Rows deleted.
    pub fn run(&self) -> Result<usize> {
        let tx = self.db.write_transaction()?;
        let mut deleted = 0;
        for (table, version_column, current) in stale_results() {
            deleted += tx.execute(
                &format!(
                    "DELETE FROM {table} WHERE {version_column} < ?1
                     AND track_id IN (SELECT id FROM tracks WHERE present_in_home = 0)"
                ),
                [current],
            )?;
        }
        tx.commit()?;
        Ok(deleted)
    }
}

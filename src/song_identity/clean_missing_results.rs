//! Missing songs keep their results only while those are current: once a
//! version goes up, their old results are deleted. Tags, set places and sound
//! tags stay. So do fingerprints and mean CLAP embeddings, whatever their
//! version: a song that comes back is matched by them, and nobody can listen to
//! a missing song again.

use anyhow::Result;

use crate::infra::db::Db;
use crate::{embedding, features};

/// Each result table, its version column and the current version.
fn stale_results() -> [(&'static str, &'static str, i64); 4] {
    [
        ("audio_features", "analyzer_version", features::VERSION),
        ("intensity_curves", "version", features::INTENSITY_VERSION),
        ("embeddings", "analyzer_version", embedding::VERSION),
        (
            "muq_track_embeddings",
            "muq_version",
            embedding::MUQ_VERSION,
        ),
    ]
}

pub struct CleanMissingResults<'a> {
    db: &'a Db,
}

impl<'a> CleanMissingResults<'a> {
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

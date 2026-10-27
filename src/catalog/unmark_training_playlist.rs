//! The user stops training a label from its playlist: the positives its
//! membership held are withdrawn, as if every member had left.

use anyhow::{Result, anyhow};

use crate::catalog::home::HomeRepository;
use crate::catalog::training_playlists::withdraw_membership;
use crate::infra::db::Db;

pub struct UnmarkTrainingPlaylist<'a> {
    db: &'a Db,
}

impl<'a> UnmarkTrainingPlaylist<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Returns how many positive examples were withdrawn.
    pub fn run(&self, label: &str) -> Result<usize> {
        let tx = self.db.transaction()?;
        let homes = HomeRepository::new(&tx);
        let training = homes
            .training_playlists()?
            .into_iter()
            .find(|t| t.label == label)
            .ok_or_else(|| anyhow!("'{label}' has no training playlist"))?;
        let withdrawn = withdraw_membership(&tx, label, &training.playlist)?;
        homes.unlink(label)?;
        tx.commit()?;
        Ok(withdrawn)
    }
}

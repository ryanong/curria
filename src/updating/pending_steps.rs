//! What learning and suggesting still have to do, judged from what is stored.

use anyhow::Result;
use candle_core::Device;
use std::collections::BTreeSet;

use crate::catalog::{CatalogRepository, TrackId};
use crate::infra::db::Db;
use crate::modeling::assess_readiness::AssessReadiness;
use crate::modeling::errors::ModelError;
use crate::modeling::repository::ModelRepository;
use crate::modeling::scores::ScoreRepository;
use crate::modeling::trained_model::ModelId;

pub struct PendingSteps<'a> {
    db: &'a Db,
}

impl<'a> PendingSteps<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Whether the user's tags say anything the last full check did not see.
    pub fn learning_is_due(&self) -> Result<bool> {
        if !self.has_examples()? {
            return Ok(false);
        }
        Ok(
            self.usable_model()?.is_none()
                || AssessReadiness::new(self.db).full_check_is_stale()?,
        )
    }

    /// Whether the model has yet to judge a song that has been listened to.
    /// `unheard` songs cannot be judged.
    pub fn suggesting_is_due(&self, unheard: &BTreeSet<TrackId>) -> Result<bool> {
        let Some(model) = self.usable_model()? else {
            return Ok(false);
        };
        let unscored = ScoreRepository::new(self.db.conn()).tracks_unscored_by(model)?;
        Ok(unscored.iter().any(|track| !unheard.contains(track)))
    }

    fn has_examples(&self) -> Result<bool> {
        Ok(CatalogRepository::new(self.db.conn())
            .training_set(None)?
            .iter()
            .any(|(_, examples)| !examples.positives.is_empty()))
    }

    /// The latest model, unless an older curria made it.
    fn usable_model(&self) -> Result<Option<ModelId>> {
        match ModelRepository::new(self.db.conn()).latest(&Device::Cpu) {
            Ok(model) => Ok(model.and_then(|model| model.id)),
            Err(
                ModelError::NotFound
                | ModelError::IncompatibleAnalyzer { .. }
                | ModelError::IncompatibleLayout { .. },
            ) => Ok(None),
            Err(ModelError::Other(error)) => Err(error),
        }
    }
}

//! Report the latest model's per-label readiness verdicts.

use anyhow::Result;
use std::collections::HashMap;

use crate::catalog::CatalogRepository;
use crate::infra::db::Db;
use crate::modeling::readiness::{CurveFindings, ReadinessVerdict};
use crate::modeling::repository::ModelRepository;
use crate::modeling::trained_model::ModelId;

/// What is known about readiness.
#[derive(Debug, Clone)]
pub enum ReadinessAssessment {
    /// No model has been trained, so nothing has been measured.
    NoModel,
    /// The latest model has no stored verdicts.
    Unmeasured { model_id: ModelId },
    Measured {
        /// The latest model's verdicts, in label order.
        verdicts: Vec<ReadinessVerdict>,
        /// By label, what the last full check to measure it found. A quick
        /// verdict has no learning curve of its own.
        curve_findings: HashMap<String, CurveFindings>,
        /// Labels whose examples changed since the model was trained. Empty
        /// when the model predates recording its label snapshot.
        changed_since_training: Vec<String>,
    },
}

pub struct AssessReadiness<'a> {
    db: &'a Db,
}

impl<'a> AssessReadiness<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Whether any rating is newer than the last full check.
    pub fn full_check_is_stale(&self) -> Result<bool> {
        let catalog = CatalogRepository::new(self.db.conn());
        let checked_at = ModelRepository::new(self.db.conn()).last_full_check_as_of()?;
        Ok(!catalog
            .labels_changed_since(&checked_at.unwrap_or_default())?
            .is_empty())
    }

    pub fn run(&self) -> Result<ReadinessAssessment> {
        let models = ModelRepository::new(self.db.conn());
        let Some(model_id) = models.latest_id()? else {
            return Ok(ReadinessAssessment::NoModel);
        };
        let verdicts = models.readiness(model_id)?;
        if verdicts.is_empty() {
            return Ok(ReadinessAssessment::Unmeasured { model_id });
        }
        let changed_since_training = match models.trained_as_of(model_id)? {
            Some(at) => CatalogRepository::new(self.db.conn()).labels_changed_since(&at)?,
            None => Vec::new(),
        };
        Ok(ReadinessAssessment::Measured {
            verdicts,
            curve_findings: models.latest_curve_findings()?,
            changed_since_training,
        })
    }
}

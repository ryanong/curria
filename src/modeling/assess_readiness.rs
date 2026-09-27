//! Report the latest model's per-label readiness verdicts.

use anyhow::Result;

use crate::infra::db::Db;
use crate::modeling::readiness::ReadinessVerdict;
use crate::modeling::repository::ModelRepository;
use crate::modeling::trained_model::ModelId;

/// What is known about readiness.
#[derive(Debug, Clone)]
pub enum ReadinessAssessment {
    /// No model has been trained, so nothing has been measured.
    NoModel,
    /// The latest model has no stored verdicts.
    Unmeasured { model_id: ModelId },
    /// The latest model's verdicts, in label order.
    Measured { verdicts: Vec<ReadinessVerdict> },
}

pub struct AssessReadiness<'a> {
    db: &'a Db,
}

impl<'a> AssessReadiness<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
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
        Ok(ReadinessAssessment::Measured { verdicts })
    }
}

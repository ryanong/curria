//! Bring what curria knows up to date with the user's ratings: train on them,
//! check readiness, and refresh the unrated suggestions, as one unit.

use crate::embedding::encoder::detect_device;
use crate::infra::db::Db;
use crate::infra::progress::Progress;
use crate::modeling::classify_tracks::{ClassifyOptions, ClassifyReport, classify};
use crate::modeling::errors::TrainingError;
use crate::modeling::readiness::ReadinessBar;
use crate::modeling::train_model::{Check, TrainModel, TrainOptions, TrainOutcome};

/// What an update trained and suggested.
pub struct UpdateReport {
    pub trained: TrainOutcome,
    pub classified: ClassifyReport,
}

pub struct UpdateModel<'a> {
    db: &'a Db,
    bar: ReadinessBar,
}

impl<'a> UpdateModel<'a> {
    pub fn new(db: &'a Db, bar: ReadinessBar) -> Self {
        Self { db, bar }
    }

    /// Train on the current ratings, then suggest and withdraw unrated labels
    /// by the new model. A failed or cancelled update changes nothing: the
    /// previous model, its verdicts and its suggestions stay in use.
    pub fn run(
        &self,
        check: Check,
        progress: &dyn Progress,
    ) -> Result<UpdateReport, TrainingError> {
        let options = TrainOptions {
            check,
            ..TrainOptions::default()
        };
        let device = detect_device()?;
        let (trained, classified) =
            TrainModel::new(self.db, self.bar).run_then(&options, progress, |conn| {
                let refresh = ClassifyOptions {
                    reclassify_all: true,
                    ..ClassifyOptions::default()
                };
                Ok(classify(conn, &refresh, &device)?)
            })?;
        Ok(UpdateReport {
            trained,
            classified,
        })
    }
}

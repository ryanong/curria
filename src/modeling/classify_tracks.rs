//! Apply the latest trained model to every track, proposing each label above
//! its threshold through the catalog, with the readiness gate's provenance
//! marker on any label the model has not proved itself ready for.

use candle_core::Device;
use std::collections::{BTreeMap, HashMap};

use crate::catalog::{CatalogRepository, TrackId};
use crate::embedding::encoder::EMBEDDING_DIM;
use crate::embedding::repository::EmbeddingRepository;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::modeling::errors::ModelError;
use crate::modeling::featurization::build_feature_vector;
use crate::modeling::readiness::ReadinessVerdict;
use crate::modeling::repository::ModelRepository;
use crate::modeling::trained_model::TrainedModel;

/// How many computed features an attribution names, largest first.
const ATTRIBUTED_FEATURES: usize = 4;

/// How to classify.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClassifyOptions {
    /// Diagnostic override replacing every label's calibrated threshold.
    pub threshold: Option<f64>,
    /// Clear every track's predictions first and classify afresh.
    pub reclassify_all: bool,
    /// Attribute each stored prediction to the features behind it.
    pub explain: bool,
    /// Store every prediction with ordinary provenance, ignoring readiness.
    pub disable_gate: bool,
}

/// What a classification run did.
#[derive(Debug, Clone)]
pub struct ClassifyReport {
    /// The model predates feature-layout versioning, so its layout was taken
    /// to be the legacy embedding-only one.
    pub legacy_layout: bool,
    /// Every label fell back to the default threshold: the model has no
    /// calibrated thresholds and no override was given.
    pub uncalibrated: bool,
    /// Tracks considered.
    pub considered: usize,
    /// Tracks skipped for having no embedding.
    pub missing_embeddings: Vec<TrackId>,
    /// Every track that was classified, with the predictions stored for it.
    pub classified: Vec<TrackPredictions>,
    /// Predictions stored per label, by label name.
    pub label_counts: BTreeMap<String, usize>,
    pub gate: Gate,
}

/// The predictions stored for one track.
#[derive(Debug, Clone)]
pub struct TrackPredictions {
    pub track_id: TrackId,
    pub stored: Vec<StoredPrediction>,
}

#[derive(Debug, Clone)]
pub struct StoredPrediction {
    pub label: String,
    pub confidence: f32,
    /// Present when attribution was requested.
    pub attribution: Option<Attribution>,
}

/// Why a track got a label. For a linear head the answer is exact — weight ×
/// value per feature — with undefined computed features contributing nothing.
#[derive(Debug, Clone)]
pub struct Attribution {
    /// The embedding block's summed contribution; its dimensions are not
    /// individually interpretable.
    pub embedding: f32,
    /// The largest computed-feature contributions, by magnitude.
    pub top_features: Vec<(String, f32)>,
}

/// How the readiness gate treated this run's predictions.
#[derive(Debug, Clone)]
pub enum Gate {
    /// Disabled on request: every prediction has ordinary provenance.
    Disabled,
    /// The model was never measured: unverified, not unready.
    Unverified,
    /// Predictions for these unready labels were stored as provisional.
    Applied { gated: Vec<ReadinessVerdict> },
}

pub struct ClassifyTracks<'a> {
    db: &'a Db,
}

impl<'a> ClassifyTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Classify every track with the latest model, predicting on `device`.
    ///
    /// Which labels get stored is decided per label by the catalog, which
    /// declines any label the track already carries.
    pub fn run(
        &self,
        options: &ClassifyOptions,
        device: &Device,
    ) -> Result<ClassifyReport, ModelError> {
        let models = ModelRepository::new(self.db.conn());
        let model = models.latest(device)?.ok_or(ModelError::NotFound)?;
        model.ensure_compatible()?;

        let model_id = model.id.expect("a loaded model has an id");
        let verdicts = models.readiness(model_id)?;
        let provisional = provisional_labels(&model, &verdicts, options.disable_gate);
        let weights = if options.explain {
            Some(model.linear_weights()?)
        } else {
            None
        };

        let catalog = CatalogRepository::new(self.db.conn());
        let embeddings = EmbeddingRepository::new(self.db.conn());
        let features = FeatureRepository::new(self.db.conn());
        let tracks = catalog.audio_sources()?;

        let mut report = ClassifyReport {
            legacy_layout: model.has_legacy_layout(),
            uncalibrated: options.threshold.is_none() && model.thresholds.is_none(),
            considered: tracks.len(),
            missing_embeddings: Vec::new(),
            classified: Vec::new(),
            label_counts: BTreeMap::new(),
            gate: gate(&verdicts, options.disable_gate),
        };

        for track in &tracks {
            let Some(embedding) = embeddings.mean_embedding(track.id)? else {
                report.missing_embeddings.push(track.id);
                continue;
            };

            // Audio only, under the exact transform the weights were trained on.
            let computed = features.get(track.id)?;
            let vector = build_feature_vector(&embedding, computed.as_ref(), &model.standardizer);
            let confidences = model.predict(&vector)?;

            if options.reclassify_all {
                catalog.clear_predictions(track.id)?;
            }

            let mut stored = Vec::new();
            for (index, &confidence) in confidences.iter().enumerate() {
                if (confidence as f64) < model.threshold_for(index, options.threshold) {
                    continue;
                }
                let label = &model.label_names[index];
                if !catalog.propose_prediction(
                    track.id,
                    label,
                    confidence as f64,
                    provisional[index],
                )? {
                    continue;
                }
                *report.label_counts.entry(label.clone()).or_default() += 1;
                stored.push(StoredPrediction {
                    label: label.clone(),
                    confidence,
                    attribution: weights
                        .as_ref()
                        .map(|w| attribute(&model, w, index, &vector)),
                });
            }

            report.classified.push(TrackPredictions {
                track_id: track.id,
                stored,
            });
        }

        Ok(report)
    }
}

/// Per label, in model order: whether its predictions are provisional. True
/// when the gate is on, the model was measured, and the label failed its bar.
fn provisional_labels(
    model: &TrainedModel,
    verdicts: &[ReadinessVerdict],
    disable_gate: bool,
) -> Vec<bool> {
    let by_label: HashMap<&str, &ReadinessVerdict> =
        verdicts.iter().map(|v| (v.label.as_str(), v)).collect();
    model
        .label_names
        .iter()
        .map(|label| {
            !disable_gate
                && !verdicts.is_empty()
                && by_label.get(label.as_str()).is_some_and(|v| !v.ready)
        })
        .collect()
}

fn gate(verdicts: &[ReadinessVerdict], disable_gate: bool) -> Gate {
    if disable_gate {
        Gate::Disabled
    } else if verdicts.is_empty() {
        Gate::Unverified
    } else {
        Gate::Applied {
            gated: verdicts.iter().filter(|v| !v.ready).cloned().collect(),
        }
    }
}

/// Attribute label `label`'s logit for `vector` to its features.
fn attribute(model: &TrainedModel, weights: &[f32], label: usize, vector: &[f32]) -> Attribution {
    let row = &weights[label * model.feature_dim()..(label + 1) * model.feature_dim()];
    let embedding = (0..EMBEDDING_DIM).map(|f| row[f] * vector[f]).sum();

    let columns = model.standardizer.columns();
    let mut top_features: Vec<(String, f32)> = (0..model.standardizer.dim())
        .map(|j| {
            let f = EMBEDDING_DIM + j;
            (columns[j].name.to_string(), row[f] * vector[f])
        })
        .filter(|(_, v)| v.abs() > 1e-6)
        .collect();
    top_features.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    top_features.truncate(ATTRIBUTED_FEATURES);

    Attribution {
        embedding,
        top_features,
    }
}

//! Apply the latest trained model to every track: record its score for every
//! label, and suggest each label above its threshold through the catalog.
//! Scores for a label the model has not proved itself ready for carry the
//! readiness gate's provisional marker.

use candle_core::Device;
use rusqlite::Connection;
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use crate::catalog::{CatalogRepository, LabelRepository, TrackId};
use crate::embedding::MATCHING_DIM;
use crate::infra::db::Db;
use crate::modeling::errors::ModelError;
use crate::modeling::featurization::{EMBEDDING_BLOCK_DIM, build_feature_vector};
use crate::modeling::readiness::ReadinessVerdict;
use crate::modeling::repository::ModelRepository;
use crate::modeling::scores::ScoreRepository;
use crate::modeling::track_inputs::{MissingInput, TrackInputReader};
use crate::modeling::trained_model::TrainedModel;

/// How many computed features an attribution names, largest first.
const ATTRIBUTED_FEATURES: usize = 4;

/// How to classify.
#[derive(Debug, Clone, Copy, Default)]
pub struct ClassifyOptions {
    /// Diagnostic override replacing every label's calibrated threshold.
    pub threshold: Option<f64>,
    /// Also withdraw unrated suggestions that no longer clear their
    /// threshold. Rated labels are never touched.
    pub reclassify_all: bool,
    /// Attribute each stored prediction to the features behind it.
    pub explain: bool,
    /// Store every prediction with ordinary provenance, ignoring readiness.
    pub disable_gate: bool,
}

/// What a classification run did.
#[derive(Debug, Clone)]
pub struct ClassifyReport {
    /// Every label fell back to the default threshold: the model has no
    /// calibrated thresholds and no override was given.
    pub uncalibrated: bool,
    /// Tracks considered.
    pub considered: usize,
    /// Tracks skipped for not having been listened to.
    pub missing_embeddings: usize,
    /// Tracks skipped for lacking current computed features.
    pub missing_features: usize,
    /// Every track that was classified, with the suggestions newly stored for
    /// it.
    pub classified: Vec<TrackPredictions>,
    /// Suggestions newly stored per label, by label name.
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
    /// The matching block's summed contribution; its dimensions are not
    /// individually interpretable, and neither are the tagging block's.
    pub matching: f32,
    pub tagging: f32,
    /// The computed-feature block's summed contribution.
    pub computed: f32,
    /// The label's constant term. With the three blocks above it adds up to
    /// the label's logit.
    pub bias: f32,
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
    /// Every label is scored; which suggestions get stored is decided by the
    /// catalog, which declines any pair that already has a row.
    pub fn run(
        &self,
        options: &ClassifyOptions,
        device: &Device,
    ) -> Result<ClassifyReport, ModelError> {
        // One transaction for the run: every label is scored for every track.
        let tx = self.db.write_transaction()?;
        let report = classify(&tx, options, device)?;
        tx.commit()?;
        Ok(report)
    }
}

/// Classify every track with the latest model, over a connection the caller
/// holds a transaction on.
pub(crate) fn classify(
    conn: &Connection,
    options: &ClassifyOptions,
    device: &Device,
) -> Result<ClassifyReport, ModelError> {
    let models = ModelRepository::new(conn);
    let model = models.latest(device)?.ok_or(ModelError::NotFound)?;

    let model_id = model.id.expect("a loaded model has an id");
    let verdicts = models.readiness(model_id)?;
    let provisional = provisional_labels(&model, &verdicts, options.disable_gate);
    let weights = if options.explain {
        Some(model.linear_weights()?)
    } else {
        None
    };

    let catalog = CatalogRepository::new(conn);
    let labels = LabelRepository::new(conn);
    let inputs = TrackInputReader::new(conn)?;
    let scores = ScoreRepository::new(conn);
    let tracks = catalog.audio_sources()?;

    let mut report = ClassifyReport {
        uncalibrated: options.threshold.is_none() && model.thresholds.is_none(),
        considered: tracks.len(),
        missing_embeddings: 0,
        missing_features: 0,
        classified: Vec::new(),
        label_counts: BTreeMap::new(),
        gate: gate(&verdicts, options.disable_gate),
    };

    for track in &tracks {
        let inputs = match inputs.read(track.id)? {
            Ok(inputs) => inputs,
            Err(MissingInput::Embedding) => {
                report.missing_embeddings += 1;
                continue;
            }
            Err(MissingInput::Features) => {
                report.missing_features += 1;
                continue;
            }
        };

        // Audio only, under the exact transform the weights were trained on.
        let vector = build_feature_vector(
            &inputs.matching,
            &inputs.tagging,
            Some(&inputs.computed),
            &model.standardizer,
        );
        let confidences = model.predict(&vector)?;

        let mut stored = Vec::new();
        for (index, &confidence) in confidences.iter().enumerate() {
            let label = &model.label_names[index];
            scores.record(
                track.id,
                label,
                model_id,
                confidence as f64,
                provisional[index],
            )?;

            let clears = (confidence as f64) >= model.threshold_for(index, options.threshold);
            if !clears {
                if options.reclassify_all {
                    labels.withdraw_unrated_suggestion(track.id, label)?;
                }
                continue;
            }
            if !labels.suggest(track.id, label)? {
                continue;
            }
            *report.label_counts.entry(label.clone()).or_default() += 1;
            stored.push(StoredPrediction {
                label: label.clone(),
                confidence,
                attribution: weights
                    .as_ref()
                    .map(|(w, bias)| attribute(&model, w, bias[index], index, &vector)),
            });
        }

        report.classified.push(TrackPredictions {
            track_id: track.id,
            stored,
        });
    }

    Ok(report)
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
fn attribute(
    model: &TrainedModel,
    weights: &[f32],
    bias: f32,
    label: usize,
    vector: &[f32],
) -> Attribution {
    let row = &weights[label * model.feature_dim()..(label + 1) * model.feature_dim()];
    let contribution = |block: Range<usize>| block.map(|f| row[f] * vector[f]).sum();

    let columns = model.standardizer.columns();
    let mut top_features: Vec<(String, f32)> = (0..model.standardizer.dim())
        .map(|j| {
            let f = EMBEDDING_BLOCK_DIM + j;
            (columns[j].name.to_string(), row[f] * vector[f])
        })
        .filter(|(_, v)| v.abs() > 1e-6)
        .collect();
    top_features.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    top_features.truncate(ATTRIBUTED_FEATURES);

    Attribution {
        matching: contribution(0..MATCHING_DIM),
        tagging: contribution(MATCHING_DIM..EMBEDDING_BLOCK_DIM),
        computed: contribution(EMBEDDING_BLOCK_DIM..vector.len()),
        bias,
        top_features,
    }
}

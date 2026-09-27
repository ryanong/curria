//! A trained classifier together with everything needed to apply it exactly
//! as it was trained: the feature transform, the per-label decision
//! thresholds, and the embedding and feature regimes it was fit under.

use anyhow::Result;
use candle_core::{Device, Tensor};

use crate::embedding;
use crate::embedding::encoder::EMBEDDING_DIM;
use crate::modeling::classifier::MultiLabelClassifier;
use crate::modeling::errors::ModelError;
use crate::modeling::featurization::{
    FeatureStandardizer, RETAINED_GROUPS, feature_layout_descriptor,
};

/// The decision threshold a label falls back to without calibration.
pub const DEFAULT_THRESHOLD: f64 = 0.5;

/// A model's persisted identity: the `models.id` primary key.
pub type ModelId = i64;

/// The trained model aggregate.
pub struct TrainedModel {
    /// `None` until the model has been saved.
    pub id: Option<ModelId>,
    /// Label names, in the order of the classifier's outputs.
    pub label_names: Vec<String>,
    head: MultiLabelClassifier,
    /// The transform the weights were trained under. Applying statistics fit
    /// on different data would silently change what the model means.
    pub standardizer: FeatureStandardizer,
    /// Calibrated per-label thresholds, in label order. `None` for a model
    /// trained before calibration existed, or whose readiness run failed.
    pub thresholds: Option<Vec<f64>>,
    /// The feature-layout descriptor the weights assume. `None` for a model
    /// stored before layouts existed: the legacy embedding-only layout.
    pub feature_layout: Option<String>,
    /// The analyzer version of the embeddings it was fit to. `None` for a
    /// model saved before analyzer versions were tracked.
    pub analyzer_version: Option<i64>,
}

impl TrainedModel {
    /// A freshly trained, unsaved model under the current regimes.
    pub fn new(
        label_names: Vec<String>,
        head: MultiLabelClassifier,
        standardizer: FeatureStandardizer,
        thresholds: Option<Vec<f64>>,
    ) -> Self {
        Self {
            id: None,
            label_names,
            head,
            feature_layout: Some(feature_layout_descriptor(&standardizer.groups)),
            standardizer,
            thresholds,
            analyzer_version: Some(embedding::VERSION),
        }
    }

    /// Rebuild a stored model from its serialized weights, to predict on
    /// `device`.
    #[allow(clippy::too_many_arguments)]
    pub fn from_stored(
        id: ModelId,
        label_names: Vec<String>,
        weights: &[u8],
        standardizer: FeatureStandardizer,
        thresholds: Option<Vec<f64>>,
        feature_layout: Option<String>,
        analyzer_version: Option<i64>,
        device: &Device,
    ) -> Result<Self> {
        let feature_dim = EMBEDDING_DIM + standardizer.dim();
        let head =
            MultiLabelClassifier::from_weights(weights, feature_dim, label_names.len(), device)?;
        Ok(Self {
            id: Some(id),
            label_names,
            head,
            standardizer,
            thresholds,
            feature_layout,
            analyzer_version,
        })
    }

    /// Refuse a model whose weights were fit to a different embedding space or
    /// feature layout: applying it would misread every vector.
    pub fn ensure_compatible(&self) -> Result<(), ModelError> {
        if self.analyzer_version != Some(embedding::VERSION) {
            return Err(ModelError::IncompatibleAnalyzer {
                stored: self.analyzer_version,
                current: embedding::VERSION,
            });
        }
        let current = feature_layout_descriptor(RETAINED_GROUPS);
        match &self.feature_layout {
            Some(stored) if *stored != current => Err(ModelError::IncompatibleLayout {
                stored: stored.clone(),
                current,
            }),
            _ => Ok(()),
        }
    }

    /// Whether the model predates feature-layout versioning, so its layout is
    /// taken to be the legacy embedding-only one.
    pub fn has_legacy_layout(&self) -> bool {
        self.feature_layout.is_none()
    }

    /// The decision threshold for `label`: the override when given, else the
    /// label's calibrated threshold, else [`DEFAULT_THRESHOLD`].
    pub fn threshold_for(&self, label: usize, override_: Option<f64>) -> f64 {
        override_.unwrap_or_else(|| {
            self.thresholds
                .as_ref()
                .and_then(|ts| ts.get(label).copied())
                .unwrap_or(DEFAULT_THRESHOLD)
        })
    }

    /// Width of the feature vector the weights expect.
    pub fn feature_dim(&self) -> usize {
        EMBEDDING_DIM + self.standardizer.dim()
    }

    /// Per-label confidences for one feature vector.
    pub fn predict(&self, example: &[f32]) -> Result<Vec<f32>> {
        let features = Tensor::from_vec(example.to_vec(), &[1, self.feature_dim()], self.head.device())?;
        Ok(self.head.predict(&features)?.flatten_all()?.to_vec1::<f32>()?)
    }

    /// The linear head's weights, row-major over `[label][feature]`.
    pub fn linear_weights(&self) -> Result<Vec<f32>> {
        Ok(self.head.linear_weights()?.0)
    }

    pub fn serialize_weights(&self) -> Result<Vec<u8>> {
        self.head.serialize_weights()
    }
}

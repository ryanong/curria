//! Failures a client can act on, distinguishable by type rather than by
//! message. Anything else is wrapped in `Other`.

use thiserror::Error;

/// Why a stored model cannot be used.
#[derive(Debug, Error)]
pub enum ModelError {
    #[error("No trained model found. Run 'curria train' first.")]
    NotFound,

    /// The model's weights were fit to embeddings from a different analyzer.
    /// `stored` is `None` for a model saved before analyzer versions existed.
    #[error(
        "The stored model was trained under analyzer version {} but this build uses {current}. \
         Re-run 'curria ingest' then 'curria train'.",
        describe_version(*.stored)
    )]
    IncompatibleAnalyzer { stored: Option<i64>, current: i64 },

    /// The model's weights expect a different feature-vector layout.
    #[error(
        "The stored model is out of date: it was trained under feature layout {} but this \
         build produces {current}. Run 'curria train' again.",
        stored.as_deref().unwrap_or("unknown (not recorded)")
    )]
    IncompatibleLayout {
        /// `None` for a model saved before layouts were recorded.
        stored: Option<String>,
        current: String,
    },

    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// Why a model could not be trained.
#[derive(Debug, Error)]
pub enum TrainingError {
    #[error(
        "No labeled tracks found. Label tracks using folder structure, CSV, or `curria label`."
    )]
    NoLabeledTracks,

    /// Training on the rest would silently drop examples the user labeled.
    #[error(
        "{count} labeled tracks lack a current CLAP or MuQ embedding, including {example}. \
         Run 'curria ingest' first."
    )]
    MissingEmbeddings { count: usize, example: String },

    #[error(
        "{count} labeled tracks lack current audio features, including {example}. \
         Run 'curria analyze' first."
    )]
    MissingFeatures { count: usize, example: String },

    #[error("Training was cancelled.")]
    Cancelled,

    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

fn describe_version(version: Option<i64>) -> String {
    version
        .map(|v| v.to_string())
        .unwrap_or_else(|| "unknown (pre-versioning)".to_string())
}

impl From<rusqlite::Error> for ModelError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Other(e.into())
    }
}

impl From<candle_core::Error> for ModelError {
    fn from(e: candle_core::Error) -> Self {
        Self::Other(e.into())
    }
}

impl From<rusqlite::Error> for TrainingError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Other(e.into())
    }
}

impl From<candle_core::Error> for TrainingError {
    fn from(e: candle_core::Error) -> Self {
        Self::Other(e.into())
    }
}

impl From<serde_json::Error> for TrainingError {
    fn from(e: serde_json::Error) -> Self {
        Self::Other(e.into())
    }
}

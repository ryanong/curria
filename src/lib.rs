//! curria: DJ library classification and semantic search.
//!
//! A client opens a [`Library`] and drives it through the use cases below,
//! each returning a report rather than printing. The context modules hold
//! the domain types those reports carry; the CLI in [`cli`] is one client.

pub mod catalog;
pub mod cli;
pub mod embedding;
pub mod features;
pub mod infra;
#[cfg(feature = "lab")]
pub mod lab;
mod library;
pub mod modeling;
pub mod search;
pub mod signal;

pub use library::Library;

pub use infra::config::Config;
pub use infra::paths::Paths;
pub use infra::progress::{NoProgress, Progress};

pub use catalog::find_duplicates::{DuplicateReport, FindDuplicates};
pub use catalog::import_library::{ImportLibrary, ImportReport, ImportSource};
pub use catalog::label_track::{LabelOutcome, LabelTrack};
pub use catalog::list_tracks::{ListTracks, ListedTrack, TrackOrder};
pub use catalog::training_labels::TrainingLabels;
pub use embedding::ingest_tracks::{IngestPlan, IngestReport, IngestTracks, UpgradeCost};
pub use features::analyze_tracks::{AnalyzePlan, AnalyzeReport, AnalyzeTracks};
pub use modeling::assess_readiness::{AssessReadiness, ReadinessAssessment};
pub use modeling::classify_tracks::{
    Attribution, ClassifyOptions, ClassifyReport, ClassifyTracks, Gate, StoredPrediction,
    TrackPredictions,
};
pub use modeling::errors::{ModelError, TrainingError};
pub use modeling::suggest_candidates::{SuggestCandidates, Suggestions};
pub use modeling::train_model::{TrainModel, TrainOptions, TrainOutcome};
pub use search::search_library::{SearchHit, SearchLibrary, SearchOutcome, SearchReport};

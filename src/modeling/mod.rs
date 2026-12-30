//! Modeling: turning embeddings and computed features into label predictions,
//! and measuring whether those predictions can be trusted.

pub mod assess_readiness;
pub mod classifier;
pub mod classify_tracks;
pub mod device;
pub mod errors;
pub mod evaluation;
pub mod featurization;
pub mod readiness;
pub mod repository;
pub mod scores;
pub mod suggest_candidates;
pub mod track_inputs;
pub mod train_model;
pub mod trained_model;
pub mod update_model;

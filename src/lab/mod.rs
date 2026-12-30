//! Research-only code used by the `examples/` harnesses, compiled with the
//! `lab` feature. Nothing in the app depends on it.

/// Reference tempo data, read from other analysers' tags to score ours against.
pub mod traktor;

pub mod eval_report;
pub mod repository;

pub use crate::embedding::model_files::audio_model_dir;
use crate::infra::progress::Progress;

/// Progress printed straight to stderr, so a harness shows the same training
/// trace.
pub struct StderrProgress;

impl Progress for StderrProgress {
    fn note(&self, message: &str) {
        eprintln!("{message}");
    }

    fn warn(&self, message: &str) {
        eprintln!("Warning: {message}");
    }

    fn error(&self, message: &str) {
        eprintln!("Error: {message}");
    }
}

//! Computed audio features: tempo, key, articulation, dynamics and spectral
//! shape, all derived from one shared STFT pass over each track.
//!
//! The entry point is [`frames::FrameCollector`], which reduces a track's
//! spectrogram to the per-frame series in [`frames::FrameSeries`]. Each
//! estimator then reads the projection of that series it needs, so the FFT is
//! paid for once per frame rather than once per feature.

pub mod articulation;
pub mod dynamics;
pub mod features;
pub mod frames;
pub mod key;
pub mod pass;
pub mod spectral;
pub mod stats;
pub mod stereo;
pub mod tempo;
/// Reference tempo data, read from other analysers' tags to score ours against.
#[cfg(feature = "lab")]
pub mod traktor;

pub use features::{AudioFeatures, KeySegment, Mode, TempoCandidate};
pub use pass::analyze_file;

//! Computed audio features: tempo, key, articulation, dynamics and spectral
//! shape, all derived from one shared STFT pass over each track.
//!
//! The entry point is [`frames::FrameCollector`], which reduces a track's
//! spectrogram to the per-frame series in [`frames::FrameSeries`]. Each
//! estimator then reads the projection of that series it needs, so the FFT is
//! paid for once per frame rather than once per feature.

pub mod analyze_plan;
pub mod analyze_tracks;
pub(crate) mod articulation;
pub mod audio_features;
pub(crate) mod dynamics;
pub mod fingerprint;
pub mod fingerprint_repository;
pub mod frames;
mod harmonic_percussive;
pub mod intensity;
mod intensity_ingredients;
pub mod intensity_level;
mod intensity_movement;
#[cfg(test)]
mod intensity_probe;
pub mod intensity_repository;
pub(crate) mod key;
pub mod musical_key;
pub(crate) mod pass;
pub mod repository;
pub(crate) mod spectral;
pub(crate) mod stats;
pub(crate) mod stereo;
pub mod tempo;
#[cfg(test)]
mod test_audio;

pub use audio_features::{AudioFeatures, KeySegment, Mode, TempoCandidate};
pub use intensity::{INTENSITY_PARTS, INTENSITY_VERSION, IntensityCurve};
pub use intensity_level::{LevelIngredients, MeasuredIntensity};
pub use musical_key::MusicalKey;
pub use pass::analyze_file;

/// Version of the computed-feature front-end, recorded on every
/// `audio_features` row.
///
/// Separate from [`crate::embedding::VERSION`] because the two invalidate different
/// work at very different prices. Re-embedding the library means running the listening model
/// over every chunk; recomputing features means one much cheaper STFT pass.
/// Folding them into one number would make a tempo-estimator tweak trigger a
/// full re-embed, which is the kind of cost that stops people from improving
/// the estimator.
///
/// # Increment rule
///
/// Bump this whenever **any** of the following changes:
///
/// - the analysis front-end constants in [`frames`]
///   (sample rate, FFT size, hop, band or chroma layout)
/// - which frames the analysis covers
/// - any estimator's output for unchanged audio
/// - the set or meaning of fields in [`AudioFeatures`]
///
/// Bumping it makes the analysis pass recompute every feature row without a
/// flag, the same way [`crate::embedding::VERSION`] does for embeddings. A row at an
/// older version is stale, not missing: it stays queryable until it is
/// replaced, so a half-finished recomputation never leaves the library with
/// fewer features than it started with.
///
/// History:
/// - `1` — initial computed features: tempo candidates, key, articulation,
///   dynamics and spectral shape over a whole-track shared STFT
/// - `2` — added `decay_time` and `timbre_jitter`, the two stillness measures
///   that survived the probe in D16
/// - `3` — flatness and onset flux take a faster, approximate logarithm
/// - `4` — the pass also takes an audio fingerprint of each song
/// - `5` — weak beats, from 0.10, keep their tempo candidates
pub const VERSION: i64 = 5;

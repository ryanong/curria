//! Analyzer versioning.
//!
//! Every stored embedding records the analyzer version it was computed under,
//! so a front-end change invalidates stale vectors explicitly instead of
//! silently mixing embeddings computed under different regimes into one
//! vector space.
//!
//! # Increment rule
//!
//! Bump [`ANALYZER_VERSION`] whenever **any** of the following changes:
//!
//! - chunk placement (count, span, duration, or ordering) in [`crate::audio`]
//! - the **source of a track's duration**, since chunk placement is derived
//!   from it — a container-reported duration and a decoded one do not always
//!   agree (see version 3)
//! - how a chunk's samples are obtained: decoding strategy, the resampler, or
//!   its pinned quality parameters (`RESAMPLER_*` and `RESAMPLE_MARGIN_SECS`
//!   in [`crate::audio`])
//! - the mel front-end in [`crate::mel`]
//! - the audio encoder or its weights in [`crate::embeddings`]
//!
//! Bumping it makes `curria ingest` recompute every affected track without a
//! flag, and makes models trained against older vectors be rejected rather
//! than loaded against an incompatible feature space.
//!
//! History:
//! - `1` — fixed 4 chunks at 25/40/55/70% of duration, mean vector only
//! - `2` — adaptive `clamp(floor(duration/45), 4, 16)` chunks across the
//!   5%–95% span, per-chunk storage
//! - `3` — windowed decoding and band-limited resampling. Three things moved
//!   together, so one re-ingest pays for all of them: duration now comes from
//!   the container rather than from a full decode (which shifts offsets on
//!   files whose header disagrees with their audio), only the needed windows
//!   are decoded, and linear interpolation is replaced by a pinned
//!   band-limited resampler that no longer folds ultrasonic content into the
//!   mel band.
pub const ANALYZER_VERSION: i64 = 3;

/// Version of the computed-feature front-end, recorded on every
/// `audio_features` row.
///
/// Separate from [`ANALYZER_VERSION`] because the two invalidate different
/// work at very different prices. Re-embedding the library means running CLAP
/// over every chunk; recomputing features means one much cheaper STFT pass.
/// Folding them into one number would make a tempo-estimator tweak trigger a
/// full re-embed, which is the kind of cost that stops people from improving
/// the estimator.
///
/// # Increment rule
///
/// Bump this whenever **any** of the following changes:
///
/// - the analysis front-end constants in [`crate::analysis::frames`]
///   (sample rate, FFT size, hop, band or chroma layout)
/// - which frames the analysis covers
/// - any estimator's output for unchanged audio
/// - the set or meaning of fields in [`crate::analysis::AudioFeatures`]
///
/// Bumping it makes the analysis pass recompute every feature row without a
/// flag, the same way [`ANALYZER_VERSION`] does for embeddings. A row at an
/// older version is stale, not missing: it stays queryable until it is
/// replaced, so a half-finished recomputation never leaves the library with
/// fewer features than it started with.
///
/// History:
/// - `1` — initial computed features: tempo candidates, key, articulation,
///   dynamics and spectral shape over a whole-track shared STFT
/// - `2` — added `decay_time` and `timbre_jitter`, the two stillness measures
///   that survived the probe in D16
pub const FEATURE_VERSION: i64 = 2;

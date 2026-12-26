//! The two embeddings stored for every track: CLAP's, from its log-mel front
//! end and audio and text encoders, and MuQ's, which only the classifier reads.

pub mod encoder;
pub mod ingest_plan;
pub mod ingest_tracks;
pub mod mel;
pub(crate) mod model_files;
pub mod muq;
pub mod muq_repository;
pub mod repository;
pub mod vectors;

/// The analyzer version, recorded on every stored CLAP embedding.
///
/// Every stored embedding records the analyzer version it was computed under,
/// so a front-end change invalidates stale vectors explicitly instead of
/// silently mixing embeddings computed under different regimes into one
/// vector space.
///
/// # Increment rule
///
/// Bump [`VERSION`] whenever **any** of the following changes:
///
/// - chunk placement (count, span, duration, or ordering) in [`crate::signal`]
/// - the **source of a track's duration**, since chunk placement is derived
///   from it — a container-reported duration and a decoded one do not always
///   agree (see version 3)
/// - how a chunk's samples are obtained: decoding strategy, the resampler, or
///   its pinned quality parameters (`RESAMPLER_*` and `RESAMPLE_MARGIN_SECS`
///   in [`crate::signal`])
/// - the mel front-end in [`mel`], or the transform under it in
///   [`crate::signal::stft`]
/// - the audio encoder or its weights in [`encoder`]
///
/// MuQ embeds the same windows, so every rule above except the last two —
/// CLAP's own front end and encoder — also requires bumping [`MUQ_VERSION`].
///
/// Bumping it makes ingest recompute every affected track without being
/// asked, and makes models trained against older vectors be rejected rather
/// than loaded against an incompatible feature space.
///
/// History:
/// - `1` — fixed 4 chunks at 25/40/55/70% of duration, mean vector only
/// - `2` — adaptive `clamp(floor(duration/45), 4, 16)` chunks across the
///   5%–95% span, per-chunk storage
/// - `3` — windowed decoding and band-limited resampling. Three things moved
///   together, so one re-ingest pays for all of them: duration now comes from
///   the container rather than from a full decode (which shifts offsets on
///   files whose header disagrees with their audio), only the needed windows
///   are decoded, and linear interpolation is replaced by a pinned
///   band-limited resampler that no longer folds ultrasonic content into the
///   mel band.
/// - `4` — the mel front-end takes a real-input FFT, which rounds differently
pub const VERSION: i64 = 4;

/// The version recorded on every stored MuQ embedding, separate from
/// [`VERSION`] so that changing one encoder never recomputes the other's
/// vectors.
///
/// # Increment rule
///
/// Bump [`MUQ_VERSION`] whenever **any** of the following changes:
///
/// - window placement or how a window's samples are obtained, which also
///   requires bumping [`VERSION`]
/// - how a window is resampled to MuQ's input rate in [`muq`]
/// - how window embeddings are combined into the track's vector in [`muq`]
/// - the model file written by `scripts/export_muq.py`: its weights, its layers
///   or its front end
///
/// Bumping it makes ingest recompute every MuQ embedding and no CLAP
/// embedding. It is part of the classifier's feature layout, so models trained
/// on the older vectors are refused.
pub const MUQ_VERSION: i64 = 1;

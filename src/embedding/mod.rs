//! CLAP embeddings: the log-mel front end, the audio and text encoders, and
//! the vectors stored for every track.

pub mod encoder;
pub mod ingest_tracks;
pub mod mel;
pub mod repository;

/// The analyzer version, recorded on every stored embedding.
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
/// - the mel front-end in [`mel`]
/// - the audio encoder or its weights in [`encoder`]
///
/// Bumping it makes `curria ingest` recompute every affected track without a
/// flag, and makes models trained against older vectors be rejected rather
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
pub const VERSION: i64 = 3;

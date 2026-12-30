//! What the listening model, MuQ-MuLan, hears in every song: a matching
//! embedding, comparable with text and between songs, and a tagging embedding,
//! which only the classifier reads. One pass over a window gives both.

pub mod audio_encoder;
pub mod ingest_plan;
pub mod ingest_tracks;
pub(crate) mod model_files;
mod onnx;
pub mod repository;
#[cfg(test)]
mod saved_vectors;
pub mod text_encoder;
pub mod vectors;

/// Width of a matching embedding, and of a text's.
pub const MATCHING_DIM: usize = 512;

/// Width of a tagging embedding.
pub const TAGGING_DIM: usize = 1024;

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
/// - how window embeddings are combined into the track's in [`repository`]
/// - the model files written by `scripts/export_muq_mulan.py`: their weights,
///   their layers or their front end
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
/// - `5` — MuQ-MuLan, on 24 kHz windows, gives both embeddings
pub const VERSION: i64 = 5;

//! Audio as samples: decoding files, converting sample rates, cutting chunks
//! and taking spectra.

mod chunks;
mod decoder;
mod resampler;
pub mod stft;
#[cfg(test)]
mod test_audio;

pub use chunks::{
    AudioChunk, CHUNK_DURATION_SECS, CHUNK_SAMPLES, ExtractedChunks, MAX_CHUNKS, MIN_CHUNKS,
    SPAN_END, SPAN_START, TARGET_SAMPLE_RATE, chunk_count_for_duration, chunk_offsets,
    extract_chunks, extract_chunks_from_file,
};
#[cfg(any(test, feature = "lab"))]
pub use decoder::load_audio;
pub use decoder::{TrackInfo, WindowedDecoder};
pub use resampler::{StreamResampler, resample};

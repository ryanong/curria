//! Choosing and cutting the stretches of a track that are embedded.

use anyhow::{Result, bail, ensure};
use audioadapter_buffers::direct::InterleavedSlice;
use rubato::Resampler;
use std::path::Path;

use crate::signal::decoder::WindowedDecoder;
use crate::signal::resampler::{build_resampler, resample};

/// Duration of each chunk in seconds.
pub const CHUNK_DURATION_SECS: f64 = 10.0;

/// Fraction of the track where the sampling span begins. Starting at 5%
/// rather than 0% skips leading silence, which the mel front-end would
/// otherwise encode as near-silent frames.
pub const SPAN_START: f64 = 0.05;

/// Fraction of the track where the sampling span ends (avoids fade-outs).
pub const SPAN_END: f64 = 0.95;

/// One chunk per this many seconds of audio, before clamping.
const SECONDS_PER_CHUNK: f64 = 45.0;

/// Minimum number of chunks per track.
pub const MIN_CHUNKS: usize = 4;

/// Maximum number of chunks per track. The cap under-samples tracks longer
/// than ~13 minutes; that is an accepted trade-off.
pub const MAX_CHUNKS: usize = 16;

/// The sample rate the listening model hears.
pub const TARGET_SAMPLE_RATE: u32 = 24_000;

/// Samples in one chunk at the target rate.
pub const CHUNK_SAMPLES: usize = (CHUNK_DURATION_SECS * TARGET_SAMPLE_RATE as f64) as usize;

/// Audio decoded on each side of a window and discarded after resampling.
///
/// A band-limited resampler has filter state, so the first output samples of
/// an isolated window are computed against silence rather than against the
/// audio that really precedes them. Decoding this much context on each side
/// and dropping it afterwards makes a chunk depend only on the track's audio
/// and the requested offset, not on where the decode happened to begin. It is
/// part of the analyzer version for the same reason the profile above is.
const RESAMPLE_MARGIN_SECS: f64 = 0.1;

/// A single extracted audio chunk and where it came from in the track.
#[derive(Debug, Clone)]
pub struct AudioChunk {
    /// Position of the chunk's start within the track, in seconds.
    pub offset_secs: f64,
    /// Exactly `CHUNK_DURATION_SECS` worth of 24 kHz mono samples.
    pub samples: Vec<f32>,
}

/// Number of chunks to extract for a track of the given duration:
/// `clamp(floor(duration_secs / 45), 4, 16)`.
///
/// Pure in `duration_secs`, so chunk placement is fully deterministic and
/// reproducible across runs.
pub fn chunk_count_for_duration(duration_secs: f64) -> usize {
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return MIN_CHUNKS;
    }
    ((duration_secs / SECONDS_PER_CHUNK).floor() as i64).clamp(MIN_CHUNKS as i64, MAX_CHUNKS as i64)
        as usize
}

/// Chunk start offsets in seconds, evenly spaced across the 5%–95% span.
///
/// Chunks never overlap. If the span cannot hold
/// [`chunk_count_for_duration`] non-overlapping chunks, as many as fit are
/// returned instead (the caller is expected to warn and proceed).
pub fn chunk_offsets(duration_secs: f64) -> Vec<f64> {
    if !duration_secs.is_finite() || duration_secs <= 0.0 {
        return Vec::new();
    }

    let span_start = SPAN_START * duration_secs;
    let span_end = (SPAN_END * duration_secs).min(duration_secs);
    let span_len = span_end - span_start;

    if span_len < CHUNK_DURATION_SECS {
        // Not even one full chunk fits inside the span; take one from the start
        // of the track and let the extractor zero-pad it.
        return vec![0.0];
    }

    // Largest chunk count the span can hold without overlap.
    let fits = (span_len / CHUNK_DURATION_SECS).floor() as usize;
    let count = chunk_count_for_duration(duration_secs).min(fits).max(1);

    if count == 1 {
        return vec![span_start];
    }

    let last_start = span_end - CHUNK_DURATION_SECS;
    let step = (last_start - span_start) / (count - 1) as f64;

    (0..count).map(|i| span_start + step * i as f64).collect()
}

/// Extract multi-chunk audio segments from a decoded track.
///
/// Returns `clamp(floor(duration / 45), 4, 16)` chunks (or as many as fit for
/// short tracks), each exactly `CHUNK_DURATION_SECS` seconds long, evenly
/// spaced across the 5%–95% span of the track.
pub fn extract_chunks(samples: &[f32], sample_rate: u32) -> Vec<AudioChunk> {
    let chunk_samples = (CHUNK_DURATION_SECS * sample_rate as f64) as usize;
    let total_samples = samples.len();

    if total_samples == 0 || chunk_samples == 0 {
        return Vec::new();
    }

    let duration_secs = total_samples as f64 / sample_rate as f64;

    chunk_offsets(duration_secs)
        .into_iter()
        .filter_map(|offset_secs| {
            let start = (offset_secs * sample_rate as f64) as usize;
            if start >= total_samples {
                return None;
            }
            let end = (start + chunk_samples).min(total_samples);
            let mut chunk = samples[start..end].to_vec();
            // Zero-pad the tail only when the track ran out of audio.
            chunk.resize(chunk_samples, 0.0);
            Some(AudioChunk {
                offset_secs,
                samples: chunk,
            })
        })
        .collect()
}

/// The chunks and the duration they were placed from, plus any decode
/// warnings raised along the way.
#[derive(Debug, Clone)]
pub struct ExtractedChunks {
    pub chunks: Vec<AudioChunk>,
    pub duration_secs: f64,
    pub warnings: Vec<String>,
}

/// Extract this track's chunks by decoding only the spans it embeds.
///
/// Chunk placement comes from the container's reported duration, so the file
/// does not need decoding before the offsets are known. When the container
/// reports no frame count, the file is decoded in full to learn its duration
/// instead — slower for those files, never wrong.
pub fn extract_chunks_from_file(path: &Path) -> Result<ExtractedChunks> {
    let mut reader = WindowedDecoder::open(path)?;
    let info = reader.info();

    let Some(duration_secs) = info.duration_secs() else {
        return extract_chunks_by_full_decode(&mut reader, path);
    };

    let window_frames = (CHUNK_DURATION_SECS * info.sample_rate as f64).round() as usize;
    let margin_frames = (RESAMPLE_MARGIN_SECS * info.sample_rate as f64).round() as u64;
    let mut chunks = Vec::new();

    for offset_secs in chunk_offsets(duration_secs) {
        let start_frame = (offset_secs * info.sample_rate as f64) as u64;
        // Decode context on both sides so the resampler's filter is warmed up
        // over the audio that really precedes the chunk. A chunk at the very
        // start of a track has none to warm up on, which is not a defect: no
        // audio precedes it there either.
        let lead = margin_frames.min(start_frame);
        let padded = (lead + window_frames as u64 + margin_frames) as usize;

        let window = reader.read_window(start_frame - lead, padded)?;
        if window.len() <= lead as usize {
            continue;
        }
        chunks.push(AudioChunk {
            offset_secs,
            samples: fit_chunk(&window, info.sample_rate, lead as usize)?,
        });
    }

    if chunks.is_empty() {
        bail!("No audio samples decoded from {}", path.display());
    }

    Ok(ExtractedChunks {
        chunks,
        duration_secs,
        warnings: reader.take_warnings(),
    })
}

/// Fallback for a container that reports no frame count: decode everything,
/// then place chunks against the decoded length.
fn extract_chunks_by_full_decode(
    reader: &mut WindowedDecoder,
    path: &Path,
) -> Result<ExtractedChunks> {
    let src_rate = reader.info().sample_rate;
    let samples = reader.read_all()?;
    if samples.is_empty() {
        bail!("No audio samples decoded from {}", path.display());
    }

    let samples = if src_rate == TARGET_SAMPLE_RATE {
        samples
    } else {
        resample(&samples, src_rate, TARGET_SAMPLE_RATE)?
    };
    let duration_secs = samples.len() as f64 / TARGET_SAMPLE_RATE as f64;

    Ok(ExtractedChunks {
        chunks: extract_chunks(&samples, TARGET_SAMPLE_RATE),
        duration_secs,
        warnings: reader.take_warnings(),
    })
}

/// Resample one decoded window to the model's rate, discard the leading
/// context margin, and fix the length at exactly [`CHUNK_SAMPLES`].
///
/// `lead_frames` is how many source frames of context precede the chunk in
/// `window`. A window is short only when the track ended inside it, in which
/// case the tail is zero-padded.
fn fit_chunk(window: &[f32], src_rate: u32, lead_frames: usize) -> Result<Vec<f32>> {
    let mut samples = if src_rate == TARGET_SAMPLE_RATE {
        window[lead_frames.min(window.len())..].to_vec()
    } else {
        let ratio = TARGET_SAMPLE_RATE as f64 / src_rate as f64;
        let lead_out = (lead_frames as f64 * ratio).round() as usize;

        let mut resampler = build_resampler(src_rate, TARGET_SAMPLE_RATE)?;
        // The retained region must begin after the filter has seen enough
        // input to have forgotten the silence it started against. rubato
        // reports that span as `output_delay`; the margin has to exceed it,
        // and this is checked rather than asserted in a comment.
        ensure!(
            lead_frames == 0 || lead_out >= resampler.output_delay(),
            "resampler context margin of {lead_out} output frames is shorter than its \
             {} frame filter delay",
            resampler.output_delay()
        );

        let input = InterleavedSlice::new(window, 1, window.len())
            .map_err(|e| anyhow::anyhow!("Cannot wrap samples for resampling: {e}"))?;
        let output = resampler
            .process_all(&input, window.len(), None)
            .map_err(|e| anyhow::anyhow!("Resampling failed: {e}"))?
            .take_data();

        output[lead_out.min(output.len())..].to_vec()
    };

    samples.resize(CHUNK_SAMPLES, 0.0);
    Ok(samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signal::test_audio::{FIXTURES, fixture, test_signal};

    #[test]
    fn chunk_count_boundaries() {
        assert_eq!(
            chunk_count_for_duration(150.0),
            4,
            "floor(150/45)=3 clamps up"
        );
        assert_eq!(chunk_count_for_duration(369.0), 8);
        assert_eq!(chunk_count_for_duration(720.0), 16);
        assert_eq!(
            chunk_count_for_duration(4294.0),
            16,
            "floor(4294/45)=95 clamps down"
        );
        assert_eq!(chunk_count_for_duration(110.0), 4);
        assert_eq!(
            chunk_count_for_duration(180.0),
            4,
            "floor(180/45)=4 exactly"
        );
    }

    #[test]
    fn offsets_stay_in_span_and_do_not_overlap() {
        for duration in [110.0, 150.0, 240.0, 369.0, 600.0, 720.0, 4294.0] {
            let offsets = chunk_offsets(duration);
            let span_start = SPAN_START * duration;
            let span_end = SPAN_END * duration;

            assert!(!offsets.is_empty(), "{duration}s yielded no chunks");
            for w in offsets.windows(2) {
                assert!(
                    w[1] - w[0] >= CHUNK_DURATION_SECS - 1e-9,
                    "chunks overlap at {duration}s: {w:?}"
                );
            }
            assert!(
                offsets[0] >= span_start - 1e-9,
                "{duration}s starts before span"
            );
            let last_end = offsets[offsets.len() - 1] + CHUNK_DURATION_SECS;
            assert!(last_end <= span_end + 1e-9, "{duration}s ends past span");
        }
    }

    #[test]
    fn offsets_are_deterministic() {
        for duration in [110.0, 369.0, 4294.0] {
            assert_eq!(chunk_offsets(duration), chunk_offsets(duration));
        }
    }

    #[test]
    fn short_track_yields_as_many_chunks_as_fit() {
        // 0.9 * 60 = 54s of span holds 5 non-overlapping 10s chunks, so the
        // 4-chunk minimum is satisfiable.
        assert_eq!(chunk_offsets(60.0).len(), 4);

        // 0.9 * 30 = 27s of span holds only 2.
        assert_eq!(chunk_offsets(30.0).len(), 2);

        // Nothing fits at all: one padded chunk from the head of the track.
        assert_eq!(chunk_offsets(8.0), vec![0.0]);
    }

    #[test]
    fn extract_chunks_reports_offsets() {
        let sample_rate = 48_000u32;
        let samples = vec![0.25f32; 369 * sample_rate as usize];
        let chunks = extract_chunks(&samples, sample_rate);

        assert_eq!(chunks.len(), 8);
        for chunk in &chunks {
            assert_eq!(chunk.samples.len(), 10 * sample_rate as usize);
        }
        assert_eq!(
            chunks.iter().map(|c| c.offset_secs).collect::<Vec<_>>(),
            chunk_offsets(369.0)
        );
    }

    #[test]
    fn windowed_extraction_yields_exact_length_chunks() {
        for name in FIXTURES {
            let path = fixture(name);
            let ExtractedChunks {
                chunks,
                duration_secs: duration,
                ..
            } = extract_chunks_from_file(&path).unwrap();

            // The 6 s fixture cannot hold a 10 s chunk in its 5%-95% span, so
            // one zero-padded chunk is taken from the head of the track.
            assert_eq!(chunks.len(), 1, "{name}");
            assert_eq!(chunks[0].offset_secs, 0.0, "{name}");
            assert_eq!(
                chunks[0].samples.len(),
                (CHUNK_DURATION_SECS * TARGET_SAMPLE_RATE as f64) as usize,
                "{name}: chunk is not exactly 10 s at the target rate"
            );
            // `tone_noxing.mp3` reports a bitrate estimate rather than a real
            // duration, which for a 6 s VBR file lands ~18% low. Chunk
            // placement still falls inside the audio, which is what matters.
            assert!(
                (4.0..7.0).contains(&duration),
                "{name}: duration {duration}"
            );
        }
    }

    #[test]
    fn full_decode_fallback_still_produces_chunks() {
        // The path taken when a container reports no frame count. It is
        // exercised directly because every fixture container does report one.
        let path = fixture("tone.flac");
        let mut reader = WindowedDecoder::open(&path).unwrap();
        let ExtractedChunks {
            chunks,
            duration_secs: duration,
            ..
        } = extract_chunks_by_full_decode(&mut reader, &path).unwrap();

        assert_eq!(chunks.len(), 1);
        assert_eq!(
            chunks[0].samples.len(),
            (CHUNK_DURATION_SECS * TARGET_SAMPLE_RATE as f64) as usize
        );
        assert!((5.0..7.0).contains(&duration), "duration {duration}");
    }

    #[test]
    fn chunk_audio_does_not_depend_on_surrounding_context() {
        // The same passage of audio, sitting at two different offsets in two
        // tracks whose surrounding material is unrelated. The chunk taken from
        // it must be identical in both, which is what lets an offset be
        // compared across tracks at all.
        let rate = 44_100u32;
        let margin = (RESAMPLE_MARGIN_SECS * rate as f64).round() as usize;
        let chunk_frames = (CHUNK_DURATION_SECS * rate as f64) as usize;
        let passage = test_signal(rate, CHUNK_DURATION_SECS + 2.0 * RESAMPLE_MARGIN_SECS, 0.0);

        // Two tracks: different lead-ins, different lengths, different
        // material either side of the shared passage.
        let mut track_a: Vec<f32> = test_signal(rate, 3.0, 11.0);
        let start_a = track_a.len() + margin;
        track_a.extend_from_slice(&passage);
        track_a.extend(test_signal(rate, 2.0, 77.0));

        let mut track_b: Vec<f32> = test_signal(rate, 7.5, 913.0);
        let start_b = track_b.len() + margin;
        track_b.extend_from_slice(&passage);
        track_b.extend(test_signal(rate, 30.0, 5.0));

        let cut = |track: &[f32], start: usize| {
            fit_chunk(
                &track[start - margin..start + chunk_frames + margin],
                rate,
                margin,
            )
            .unwrap()
        };
        let from_a = cut(&track_a, start_a);
        let from_b = cut(&track_b, start_b);

        assert_ne!(start_a, start_b, "the two offsets must actually differ");
        assert!(
            from_a
                .iter()
                .zip(&from_b)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "the same audio at a different offset produced a different chunk"
        );

        // And the margin genuinely does something: cutting the same chunk with
        // no context ahead of it gives a different answer, which is the
        // cold-filter error the margin exists to keep out of the output.
        let cold = fit_chunk(&passage[margin..], rate, 0).unwrap();
        let cold_error = cold
            .iter()
            .zip(&from_a)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0f32, f32::max);
        assert!(
            cold_error > 0.0,
            "the context margin changed nothing, so it is not being used"
        );
    }

    #[test]
    fn every_chunk_is_exactly_ten_seconds_at_any_source_rate() {
        for rate in [8_000u32, 11_025, 22_050, 44_100, 48_000, 96_000] {
            let margin = (RESAMPLE_MARGIN_SECS * rate as f64).round() as usize;
            for lead in [0, margin] {
                let window = test_signal(
                    rate,
                    CHUNK_DURATION_SECS + 2.0 * RESAMPLE_MARGIN_SECS,
                    lead as f64,
                );
                let chunk = fit_chunk(&window, rate, lead).unwrap();
                assert_eq!(
                    chunk.len(),
                    CHUNK_SAMPLES,
                    "{rate} Hz with {lead} frames of lead"
                );
            }

            // A window cut short by the end of the track is padded, not
            // truncated.
            let short = test_signal(rate, 1.0, 0.0);
            assert_eq!(fit_chunk(&short, rate, 0).unwrap().len(), CHUNK_SAMPLES);
        }
    }

    #[test]
    fn the_context_margin_exceeds_the_resampler_filter_delay() {
        // 6.4 as a property rather than a comment: `fit_chunk` refuses a
        // margin shorter than the filter it is meant to warm up. Asserted
        // here for every rate the library can hold.
        for rate in [8_000u32, 11_025, 22_050, 44_100, 96_000] {
            let margin_out = (RESAMPLE_MARGIN_SECS * rate as f64).round()
                * TARGET_SAMPLE_RATE as f64
                / rate as f64;
            let delay = build_resampler(rate, TARGET_SAMPLE_RATE)
                .unwrap()
                .output_delay();
            assert!(
                margin_out.round() as usize >= delay,
                "{rate} Hz: margin is {margin_out} output frames against a {delay} frame delay"
            );
        }
    }

    #[test]
    fn chunk_offsets_are_stable_across_runs_of_the_same_file() {
        let path = fixture("tone.mp3");
        let first = extract_chunks_from_file(&path).unwrap();
        let second = extract_chunks_from_file(&path).unwrap();

        assert_eq!(first.duration_secs, second.duration_secs);
        assert_eq!(
            first
                .chunks
                .iter()
                .map(|c| c.offset_secs)
                .collect::<Vec<_>>(),
            second
                .chunks
                .iter()
                .map(|c| c.offset_secs)
                .collect::<Vec<_>>()
        );
        assert!(
            first.chunks[0]
                .samples
                .iter()
                .zip(&second.chunks[0].samples)
                .all(|(a, b)| a.to_bits() == b.to_bits()),
            "the same file produced different chunk audio on a second run"
        );
    }
}

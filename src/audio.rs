use anyhow::{Context, Result, bail};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::formats::probe::Hint;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use std::path::Path;

/// Positions within the track to extract chunks (as fractions of total duration).
const CHUNK_POSITIONS: [f64; 4] = [0.25, 0.40, 0.55, 0.70];

/// Duration of each chunk in seconds.
const CHUNK_DURATION_SECS: f64 = 10.0;

/// Target sample rate for CLAP model input.
pub const TARGET_SAMPLE_RATE: u32 = 48_000;

/// Load an audio file and decode it to mono f32 PCM samples at 48kHz.
///
/// Returns the decoded samples and the original sample rate.
pub fn load_audio(path: &Path) -> Result<(Vec<f32>, u32)> {
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open audio file: {}", path.display()))?;

    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .with_context(|| format!("Unsupported audio format: {}", path.display()))?;

    let track = format
        .default_track(TrackType::Audio)
        .context("No audio tracks found in file")?;
    let track_id = track.id;

    let audio_params = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .context("No audio codec parameters")?;

    let sample_rate = audio_params
        .sample_rate
        .context("Unknown sample rate")?;
    let channels = audio_params
        .channels
        .as_ref()
        .map(|c| c.count())
        .unwrap_or(1);

    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(audio_params, &AudioDecoderOptions::default())
        .context("Failed to create audio decoder")?;

    let mut all_samples: Vec<f32> = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(e) => return Err(e).context("Error reading audio packet"),
        };

        if packet.track_id != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(buf) => buf,
            Err(symphonia::core::errors::Error::DecodeError(msg)) => {
                eprintln!("Warning: decode error (skipping packet): {msg}");
                continue;
            }
            Err(e) => return Err(e).context("Fatal decode error"),
        };

        let num_frames = decoded.frames();
        if num_frames == 0 {
            continue;
        }

        // Copy decoded audio to interleaved f32 samples
        let mut interleaved: Vec<f32> = Vec::new();
        decoded.copy_to_vec_interleaved(&mut interleaved);

        // Convert to mono by averaging channels
        if channels > 1 {
            for frame in interleaved.chunks(channels) {
                let mono: f32 = frame.iter().sum::<f32>() / channels as f32;
                all_samples.push(mono);
            }
        } else {
            all_samples.extend_from_slice(&interleaved);
        }
    }

    if all_samples.is_empty() {
        bail!("No audio samples decoded from {}", path.display());
    }

    Ok((all_samples, sample_rate))
}

/// Resample audio from `src_rate` to `target_rate` using linear interpolation.
pub fn resample(samples: &[f32], src_rate: u32, target_rate: u32) -> Vec<f32> {
    if src_rate == target_rate {
        return samples.to_vec();
    }

    let ratio = target_rate as f64 / src_rate as f64;
    let output_len = (samples.len() as f64 * ratio) as usize;
    let mut output = Vec::with_capacity(output_len);

    for i in 0..output_len {
        let src_idx = i as f64 / ratio;
        let idx0 = src_idx.floor() as usize;
        let idx1 = (idx0 + 1).min(samples.len() - 1);
        let frac = (src_idx - idx0 as f64) as f32;
        let sample = samples[idx0] * (1.0 - frac) + samples[idx1] * frac;
        output.push(sample);
    }

    output
}

/// Extract multi-chunk audio segments from a decoded track.
///
/// Returns 4 chunks (or fewer for short tracks), each exactly `CHUNK_DURATION_SECS`
/// seconds long, sampled at positions 25%, 40%, 55%, 70% of the track.
pub fn extract_chunks(samples: &[f32], sample_rate: u32) -> Vec<Vec<f32>> {
    let chunk_samples = (CHUNK_DURATION_SECS * sample_rate as f64) as usize;
    let total_samples = samples.len();

    let mut chunks = Vec::new();

    for &pos in &CHUNK_POSITIONS {
        let start = (pos * total_samples as f64) as usize;
        let end = start + chunk_samples;

        if end <= total_samples {
            chunks.push(samples[start..end].to_vec());
        } else if start < total_samples {
            // Track too short for a full chunk at this position; take what we can
            let mut chunk = samples[start..].to_vec();
            // Pad with zeros to reach full chunk length
            chunk.resize(chunk_samples, 0.0);
            chunks.push(chunk);
        }
    }

    // For very short tracks, try to get at least one chunk from the beginning
    if chunks.is_empty() && total_samples > 0 {
        let mut chunk = samples.to_vec();
        chunk.resize(chunk_samples, 0.0);
        chunks.push(chunk);
    }

    chunks
}

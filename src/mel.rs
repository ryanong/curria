//! CLAP audio front-end: log-mel spectrogram matching HuggingFace's
//! `ClapFeatureExtractor` (`rand_trunc` path, slaney mel filters).
//!
//! Parameters are taken from `preprocessor_config.json` of
//! `laion/clap-htsat-unfused`:
//! 48 kHz, n_fft = 1024, hop = 480, 64 mel bins, 50 Hz – 14 kHz, log_mel = dB.

use rustfft::{FftPlanner, num_complex::Complex32};

/// FFT window size in samples.
pub const N_FFT: usize = 1024;

/// STFT hop length in samples.
pub const HOP_LENGTH: usize = 480;

/// Number of mel filters (CLAP `feature_size`).
pub const N_MELS: usize = 64;

/// Number of one-sided FFT frequency bins.
pub const N_FREQ_BINS: usize = N_FFT / 2 + 1;

/// Lowest mel filter frequency.
const FREQ_MIN: f64 = 50.0;

/// Highest mel filter frequency.
const FREQ_MAX: f64 = 14_000.0;

/// Sample rate the model expects.
const SAMPLE_RATE: f64 = 48_000.0;

/// Floor applied to mel energies before the dB conversion.
const MEL_FLOOR: f64 = 1e-10;

/// Number of mel frames produced for a 10 s chunk (1 + 480000 / 480).
pub const N_FRAMES: usize = 1001;

/// Convert a frequency in hertz to the mel scale (Slaney / librosa variant).
fn hertz_to_mel(freq: f64) -> f64 {
    const MIN_LOG_HERTZ: f64 = 1000.0;
    const MIN_LOG_MEL: f64 = 15.0;
    let logstep = 27.0 / 6.4f64.ln();

    if freq >= MIN_LOG_HERTZ {
        MIN_LOG_MEL + (freq / MIN_LOG_HERTZ).ln() * logstep
    } else {
        3.0 * freq / 200.0
    }
}

/// Convert a mel-scale value back to hertz (Slaney / librosa variant).
fn mel_to_hertz(mel: f64) -> f64 {
    const MIN_LOG_HERTZ: f64 = 1000.0;
    const MIN_LOG_MEL: f64 = 15.0;
    let logstep = 6.4f64.ln() / 27.0;

    if mel >= MIN_LOG_MEL {
        MIN_LOG_HERTZ * (logstep * (mel - MIN_LOG_MEL)).exp()
    } else {
        200.0 * mel / 3.0
    }
}

/// Build the mel filterbank, shape `[N_FREQ_BINS][N_MELS]`, with Slaney
/// area normalization (equivalent to `librosa.filters.mel`).
fn mel_filterbank() -> Vec<[f64; N_MELS]> {
    let mel_min = hertz_to_mel(FREQ_MIN);
    let mel_max = hertz_to_mel(FREQ_MAX);

    // N_MELS + 2 band edges, equally spaced on the mel scale.
    let mut filter_freqs = [0.0f64; N_MELS + 2];
    for (i, f) in filter_freqs.iter_mut().enumerate() {
        let mel = mel_min + (mel_max - mel_min) * i as f64 / (N_MELS + 1) as f64;
        *f = mel_to_hertz(mel);
    }

    // One-sided FFT bin centre frequencies.
    let nyquist = SAMPLE_RATE / 2.0;
    let fft_freqs: Vec<f64> = (0..N_FREQ_BINS)
        .map(|i| nyquist * i as f64 / (N_FREQ_BINS - 1) as f64)
        .collect();

    let diff: Vec<f64> = filter_freqs.windows(2).map(|w| w[1] - w[0]).collect();

    let mut bank = vec![[0.0f64; N_MELS]; N_FREQ_BINS];
    for (bin, &fft_freq) in fft_freqs.iter().enumerate() {
        for mel_idx in 0..N_MELS {
            let down = (fft_freq - filter_freqs[mel_idx]) / diff[mel_idx];
            let up = (filter_freqs[mel_idx + 2] - fft_freq) / diff[mel_idx + 1];
            let weight = down.min(up).max(0.0);
            // Slaney normalization: scale by 2 / (upper_edge - lower_edge).
            let enorm = 2.0 / (filter_freqs[mel_idx + 2] - filter_freqs[mel_idx]);
            bank[bin][mel_idx] = weight * enorm;
        }
    }

    bank
}

/// Periodic Hann window of length [`N_FFT`].
fn hann_window() -> Vec<f64> {
    (0..N_FFT)
        .map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / N_FFT as f64).cos())
        .collect()
}

/// Reusable log-mel extractor (caches the filterbank, window and FFT plan).
pub struct MelExtractor {
    filters: Vec<[f64; N_MELS]>,
    window: Vec<f64>,
    fft: std::sync::Arc<dyn rustfft::Fft<f32>>,
}

impl Default for MelExtractor {
    fn default() -> Self {
        Self::new()
    }
}

impl MelExtractor {
    pub fn new() -> Self {
        let mut planner = FftPlanner::<f32>::new();
        Self {
            filters: mel_filterbank(),
            window: hann_window(),
            fft: planner.plan_fft_forward(N_FFT),
        }
    }

    /// Compute the log-mel spectrogram of `samples` (48 kHz mono).
    ///
    /// Returns a row-major `[frames][N_MELS]` buffer flattened into a `Vec`,
    /// in decibels, exactly as CLAP's feature extractor produces it.
    pub fn log_mel(&self, samples: &[f32]) -> (Vec<f32>, usize) {
        // `center=True` reflect padding of n_fft/2 on both sides.
        let pad = N_FFT / 2;
        let padded = reflect_pad(samples, pad);
        let num_frames = if padded.len() >= N_FFT {
            1 + (padded.len() - N_FFT) / HOP_LENGTH
        } else {
            1
        };

        let mut out = vec![0.0f32; num_frames * N_MELS];
        let mut buffer: Vec<Complex32> = vec![Complex32::new(0.0, 0.0); N_FFT];
        let mut power = vec![0.0f64; N_FREQ_BINS];

        for frame in 0..num_frames {
            let start = frame * HOP_LENGTH;
            for i in 0..N_FFT {
                let sample = padded.get(start + i).copied().unwrap_or(0.0) as f64;
                buffer[i] = Complex32::new((sample * self.window[i]) as f32, 0.0);
            }
            self.fft.process(&mut buffer);

            // power = |X|^2 over the one-sided spectrum
            for (bin, p) in power.iter_mut().enumerate() {
                let c = buffer[bin];
                *p = (c.re as f64 * c.re as f64) + (c.im as f64 * c.im as f64);
            }

            // Project onto mel filters, floor, then convert to dB.
            for mel_idx in 0..N_MELS {
                let mut energy = 0.0f64;
                for (bin, p) in power.iter().enumerate() {
                    let w = self.filters[bin][mel_idx];
                    if w != 0.0 {
                        energy += w * p;
                    }
                }
                let floored = energy.max(MEL_FLOOR);
                out[frame * N_MELS + mel_idx] = (10.0 * floored.log10()) as f32;
            }
        }

        (out, num_frames)
    }
}

/// Reflect-pad a signal by `pad` samples on both ends (NumPy `mode="reflect"`).
fn reflect_pad(samples: &[f32], pad: usize) -> Vec<f32> {
    if samples.is_empty() {
        return vec![0.0; pad * 2];
    }
    if samples.len() == 1 {
        return vec![samples[0]; samples.len() + pad * 2];
    }

    let mut out = Vec::with_capacity(samples.len() + 2 * pad);
    for i in (1..=pad).rev() {
        out.push(samples[i.min(samples.len() - 1)]);
    }
    out.extend_from_slice(samples);
    for i in 1..=pad {
        let idx = samples.len().saturating_sub(1 + i);
        out.push(samples[idx]);
    }
    out
}

/// Pad or repeat a waveform to exactly `target` samples, mirroring CLAP's
/// `repeatpad` padding strategy, and truncate anything longer.
pub fn fit_waveform(samples: &[f32], target: usize) -> Vec<f32> {
    if samples.len() >= target {
        return samples[..target].to_vec();
    }
    if samples.is_empty() {
        return vec![0.0; target];
    }

    let n_repeat = target / samples.len();
    let mut out = Vec::with_capacity(target);
    for _ in 0..n_repeat.max(1) {
        out.extend_from_slice(samples);
        if out.len() >= target {
            break;
        }
    }
    out.resize(target, 0.0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mel_scale_roundtrip() {
        for hz in [0.0, 100.0, 999.0, 1000.0, 5000.0, 14000.0] {
            let back = mel_to_hertz(hertz_to_mel(hz));
            assert!((back - hz).abs() < 1e-6, "{hz} -> {back}");
        }
    }

    #[test]
    fn filterbank_shape_and_support() {
        let bank = mel_filterbank();
        assert_eq!(bank.len(), N_FREQ_BINS);
        // Every mel filter must have non-zero support.
        for mel_idx in 0..N_MELS {
            let sum: f64 = bank.iter().map(|row| row[mel_idx]).sum();
            assert!(sum > 0.0, "mel filter {mel_idx} is empty");
        }
        // DC bin is below the 50 Hz lower edge, so it must be unused.
        assert_eq!(bank[0].iter().sum::<f64>(), 0.0);
    }

    #[test]
    fn log_mel_frame_count_for_ten_seconds() {
        let extractor = MelExtractor::new();
        let samples = vec![0.0f32; 480_000];
        let (mel, frames) = extractor.log_mel(&samples);
        assert_eq!(frames, N_FRAMES);
        assert_eq!(mel.len(), N_FRAMES * N_MELS);
        // Silence floors at 10*log10(1e-10) = -100 dB.
        assert!((mel[0] + 100.0).abs() < 1e-3);
    }

    #[test]
    fn log_mel_tone_peaks_in_expected_band() {
        let extractor = MelExtractor::new();
        let freq = 1000.0f64;
        let samples: Vec<f32> = (0..480_000)
            .map(|i| (2.0 * std::f64::consts::PI * freq * i as f64 / 48_000.0).sin() as f32)
            .collect();
        let (mel, frames) = extractor.log_mel(&samples);

        // Average each mel bin over time and find the peak bin.
        let mut means = [0.0f64; N_MELS];
        for f in 0..frames {
            for m in 0..N_MELS {
                means[m] += mel[f * N_MELS + m] as f64;
            }
        }
        let peak = means
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap()
            .0;

        // 1 kHz maps to mel 15.0 on the Slaney scale; with 64 filters spanning
        // mel 0.75 (50 Hz) to 53.4 (14 kHz), that is filter ~17.6.
        assert!((16..=19).contains(&peak), "peak mel bin was {peak}");
    }

    #[test]
    fn fit_waveform_repeats_then_pads() {
        let short = vec![1.0f32, 2.0, 3.0];
        let fitted = fit_waveform(&short, 8);
        assert_eq!(fitted, vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0, 0.0, 0.0]);
        let long = vec![1.0f32; 10];
        assert_eq!(fit_waveform(&long, 4).len(), 4);
    }
}

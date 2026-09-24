//! CLAP audio front-end: log-mel spectrogram matching HuggingFace's
//! `ClapFeatureExtractor` (`rand_trunc` path, slaney mel filters).
//!
//! Parameters are taken from `preprocessor_config.json` of
//! `laion/clap-htsat-unfused`:
//! 48 kHz, n_fft = 1024, hop = 480, 64 mel bins, 50 Hz – 14 kHz, log_mel = dB.

use rustfft::{FftPlanner, num_complex::Complex32};
use std::borrow::Cow;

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

/// The frequency-domain support of one mel filter.
///
/// The dense `[bin][mel]` bank this replaces was 513 × 64 `f64`, scanned with
/// `mel_idx` fixed and `bin` walking — a 512-byte stride per step, against a
/// bank that is zero above bin 298. Of the 32,832 weights the projection
/// touched per frame, only **577** are non-zero.
///
/// A mel filter is a triangle over a handful of adjacent bins, so storing only
/// that range makes the inner loop contiguous *and* short.
#[derive(Debug, Clone, Copy)]
struct MelFilter {
    /// First FFT bin this filter touches.
    start_bin: usize,
    /// Range of [`MelFilterbank::weights`] holding this filter's weights.
    offset: usize,
    len: usize,
}

/// Mel filterbank in per-filter sparse form.
///
/// Weights for every filter live in one contiguous allocation, so iterating a
/// filter walks memory forwards and neighbouring filters stay in cache.
struct MelFilterbank {
    filters: Vec<MelFilter>,
    weights: Vec<f64>,
    /// One past the highest bin any filter touches. Bins at or above this
    /// index are zero for every filter, so their power is never needed.
    live_bins: usize,
}

/// Build the mel filterbank with Slaney area normalization (equivalent to
/// `librosa.filters.mel`).
///
/// The weights are computed exactly as the dense `[bin][mel]` version computed
/// them; only which of them are stored changes. Each filter keeps the span
/// from its first to its last non-zero weight, so the projection visits the
/// same bins, in the same increasing order, that the old `if w != 0.0` guard
/// admitted. Floating-point addition is order-sensitive, so preserving the
/// order is what makes the result bit-identical rather than merely equal to
/// within rounding.
fn mel_filterbank() -> MelFilterbank {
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

    let mut filters = Vec::with_capacity(N_MELS);
    let mut weights = Vec::new();
    let mut live_bins = 0usize;

    for mel_idx in 0..N_MELS {
        // Slaney normalization: scale by 2 / (upper_edge - lower_edge).
        let enorm = 2.0 / (filter_freqs[mel_idx + 2] - filter_freqs[mel_idx]);
        let row: Vec<f64> = fft_freqs
            .iter()
            .map(|&fft_freq| {
                let down = (fft_freq - filter_freqs[mel_idx]) / diff[mel_idx];
                let up = (filter_freqs[mel_idx + 2] - fft_freq) / diff[mel_idx + 1];
                down.min(up).max(0.0) * enorm
            })
            .collect();

        let first = row.iter().position(|w| *w != 0.0);
        let (start_bin, len) = match first {
            // UNWRAP: `rposition` cannot fail once `position` succeeded.
            Some(start) => (start, row.iter().rposition(|w| *w != 0.0).unwrap() + 1 - start),
            // A filter with no support would make the projection meaningless;
            // `filterbank_shape_and_support` asserts this never happens.
            None => (0, 0),
        };

        filters.push(MelFilter {
            start_bin,
            offset: weights.len(),
            len,
        });
        weights.extend_from_slice(&row[start_bin..start_bin + len]);
        live_bins = live_bins.max(start_bin + len);
    }

    MelFilterbank {
        filters,
        weights,
        live_bins,
    }
}

/// Periodic Hann window of length [`N_FFT`].
fn hann_window() -> Vec<f64> {
    (0..N_FFT)
        .map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / N_FFT as f64).cos())
        .collect()
}

/// Scratch buffers for one in-flight [`MelExtractor::log_mel_into`] call.
///
/// Held separately from [`MelExtractor`] so that the extractor stays immutable
/// and shareable: a track's chunks can be transformed concurrently, each task
/// carrying its own scratch, without any interior mutability. Reusing one
/// across chunks also removes the per-call padding allocation, which was
/// ~1.9 MB per 10 s chunk.
pub struct MelScratch {
    padded: Vec<f32>,
    spectrum: Vec<Complex32>,
    power: Vec<f64>,
}

impl Default for MelScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl MelScratch {
    pub fn new() -> Self {
        Self {
            padded: Vec::new(),
            spectrum: vec![Complex32::new(0.0, 0.0); N_FFT],
            power: vec![0.0f64; N_FREQ_BINS],
        }
    }
}

/// Reusable log-mel extractor (caches the filterbank, window and FFT plan).
///
/// Immutable after construction and `Send + Sync`, so one extractor can serve
/// every thread.
pub struct MelExtractor {
    filters: MelFilterbank,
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
    ///
    /// Allocates fresh scratch on every call. Use [`Self::log_mel_into`] when
    /// transforming several chunks in a row.
    pub fn log_mel(&self, samples: &[f32]) -> (Vec<f32>, usize) {
        self.log_mel_into(&mut MelScratch::new(), samples)
    }

    /// As [`Self::log_mel`], reusing caller-owned scratch buffers.
    pub fn log_mel_into(&self, scratch: &mut MelScratch, samples: &[f32]) -> (Vec<f32>, usize) {
        // `center=True` reflect padding of n_fft/2 on both sides.
        reflect_pad_into(&mut scratch.padded, samples, N_FFT / 2);
        // A frame is a whole `N_FFT` window, so a signal shorter than one
        // window is zero-filled to exactly one frame. The old per-sample
        // `get().unwrap_or(0.0)` did this implicitly; doing it once up front
        // lets the frame loop index slices directly.
        if scratch.padded.len() < N_FFT {
            scratch.padded.resize(N_FFT, 0.0);
        }
        let padded = &scratch.padded;
        let num_frames = 1 + (padded.len() - N_FFT) / HOP_LENGTH;

        let mut out = vec![0.0f32; num_frames * N_MELS];
        let spectrum = &mut scratch.spectrum;
        let power = &mut scratch.power;

        for frame in 0..num_frames {
            // `num_frames` is derived from `padded.len()`, so this window is
            // always in bounds — no per-sample bounds check is needed.
            let start = frame * HOP_LENGTH;
            let window = &padded[start..start + N_FFT];
            for ((slot, &sample), &w) in spectrum.iter_mut().zip(window).zip(&self.window) {
                *slot = Complex32::new((sample as f64 * w) as f32, 0.0);
            }
            self.fft.process(spectrum);

            // power = |X|^2 over the one-sided spectrum. Only bins some mel
            // filter actually reads are computed; above 14 kHz every weight is
            // zero, which is ~40% of the spectrum.
            for (p, c) in power.iter_mut().zip(spectrum.iter()).take(self.filters.live_bins) {
                *p = (c.re as f64 * c.re as f64) + (c.im as f64 * c.im as f64);
            }

            // Project onto mel filters, floor, then convert to dB.
            let row = &mut out[frame * N_MELS..(frame + 1) * N_MELS];
            for (slot, filter) in row.iter_mut().zip(&self.filters.filters) {
                let weights = &self.filters.weights[filter.offset..filter.offset + filter.len];
                let bins = &power[filter.start_bin..filter.start_bin + filter.len];
                let mut energy = 0.0f64;
                for (w, p) in weights.iter().zip(bins) {
                    energy += w * p;
                }
                let floored = energy.max(MEL_FLOOR);
                *slot = (10.0 * floored.log10()) as f32;
            }
        }

        (out, num_frames)
    }
}

/// Reflect-pad a signal by `pad` samples on both ends (NumPy `mode="reflect"`)
/// into a caller-owned buffer.
fn reflect_pad_into(out: &mut Vec<f32>, samples: &[f32], pad: usize) {
    out.clear();
    if samples.is_empty() {
        out.resize(pad * 2, 0.0);
        return;
    }
    if samples.len() == 1 {
        out.resize(samples.len() + pad * 2, samples[0]);
        return;
    }

    out.reserve(samples.len() + 2 * pad);
    for i in (1..=pad).rev() {
        out.push(samples[i.min(samples.len() - 1)]);
    }
    out.extend_from_slice(samples);
    for i in 1..=pad {
        let idx = samples.len().saturating_sub(1 + i);
        out.push(samples[idx]);
    }
}

/// Pad or repeat a waveform to exactly `target` samples, mirroring CLAP's
/// `repeatpad` padding strategy, and truncate anything longer.
///
/// Borrows when no work is needed. A chunk is normally already exactly
/// `target` samples, so the common case used to copy 1.9 MB to hand back
/// what the caller already had.
pub fn fit_waveform(samples: &[f32], target: usize) -> Cow<'_, [f32]> {
    if samples.len() >= target {
        return Cow::Borrowed(&samples[..target]);
    }
    if samples.is_empty() {
        return Cow::Owned(vec![0.0; target]);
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
    Cow::Owned(out)
}

#[cfg(test)]
mod fixture {
    //! The bit-identity reference for the mel front-end.
    //!
    //! `ANALYZER_VERSION` covers the mel front-end, so a change here
    //! invalidates every stored embedding. Performance work on it must
    //! therefore be provably output-preserving, and "provably" means compared
    //! against output captured from the implementation being replaced — not
    //! compared within a tolerance, which would hide exactly the drift the
    //! version rule exists to catch.

    /// Committed reference output, relative to the crate root.
    pub const PATH: &str = "tests/fixtures/mel_reference.f32";

    /// Length of the reference waveform (1 s at 48 kHz).
    const LEN: usize = 48_000;

    /// A deterministic synthetic waveform.
    ///
    /// Synthetic by requirement: the fixture is committed to the repository,
    /// and no library audio may be. Every sample is built from integer
    /// arithmetic and power-of-two divisions, so the waveform itself is
    /// bit-identical on any platform — only the mel transform's `log10` is
    /// libm-dependent, which is the property under test anyway.
    ///
    /// Four regions, so the fixture exercises more than one code path:
    /// tonal, broadband, digital silence (which must floor at -100 dB), and
    /// the two summed.
    pub fn waveform() -> Vec<f32> {
        let mut out = Vec::with_capacity(LEN);
        let mut rng: u32 = 0x5EED_1234;
        let mut noise = move || {
            // Numerical Recipes LCG; `>> 8` keeps 24 bits, so the division is
            // exact in f32.
            rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
        };
        // Triangle wave, period 128 samples (375 Hz at 48 kHz), amplitude 0.5.
        // Steps of 1/128 are exact.
        let triangle = |i: usize| -> f32 {
            let phase = (i % 128) as f32 / 128.0;
            if phase < 0.5 { phase * 2.0 - 0.5 } else { 1.5 - phase * 2.0 }
        };

        for i in 0..LEN {
            let sample = match i {
                0..16_000 => triangle(i),
                16_000..32_000 => noise() * 0.5,
                32_000..40_000 => 0.0,
                _ => triangle(i) * 0.5 + noise() * 0.25,
            };
            out.push(sample);
        }
        out
    }

    /// Absolute path to the fixture.
    pub fn file() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(PATH)
    }

    /// Read the fixture as raw little-endian `f32`.
    pub fn read() -> Option<Vec<f32>> {
        let bytes = std::fs::read(file()).ok()?;
        Some(
            bytes
                .chunks_exact(4)
                .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                .collect(),
        )
    }

    /// Overwrite the fixture. Only reachable through `CURRIA_BLESS_MEL`, so a
    /// drifting implementation cannot quietly re-bless itself.
    pub fn write(values: &[f32]) {
        let path = file();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let bytes: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        std::fs::write(&path, bytes).unwrap();
        eprintln!("blessed {} ({} values)", path.display(), values.len());
    }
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
        assert_eq!(bank.filters.len(), N_MELS);
        // Every mel filter must have non-zero support.
        for (mel_idx, filter) in bank.filters.iter().enumerate() {
            assert!(filter.len > 0, "mel filter {mel_idx} is empty");
            let weights = &bank.weights[filter.offset..filter.offset + filter.len];
            assert!(
                weights.iter().sum::<f64>() > 0.0,
                "mel filter {mel_idx} sums to zero"
            );
            assert!(
                filter.start_bin + filter.len <= N_FREQ_BINS,
                "mel filter {mel_idx} runs past the spectrum"
            );
        }
        // DC bin is below the 50 Hz lower edge, so it must be unused.
        assert!(
            bank.filters.iter().all(|f| f.start_bin > 0),
            "a filter claims the DC bin"
        );
        // The bank is zero well above 14 kHz, which is the whole point of the
        // sparse layout: the projection never looks at those bins.
        assert!(
            bank.live_bins < N_FREQ_BINS,
            "no bins were saved: live_bins {} == N_FREQ_BINS",
            bank.live_bins
        );
    }

    /// The sparse bank must hold exactly the weights the dense one held.
    ///
    /// The bit-identity fixture already proves the *output* is unchanged, but
    /// it would still pass if the bank and the projection loop had drifted in
    /// compensating directions. This pins the bank on its own, against the
    /// dense construction it replaced.
    #[test]
    fn sparse_filterbank_matches_dense() {
        let sparse = mel_filterbank();
        let dense = dense_mel_filterbank();

        for (mel_idx, filter) in sparse.filters.iter().enumerate() {
            for (bin, dense_row) in dense.iter().enumerate() {
                let want = dense_row[mel_idx];
                let got = if bin >= filter.start_bin && bin < filter.start_bin + filter.len {
                    sparse.weights[filter.offset + bin - filter.start_bin]
                } else {
                    // Outside the stored span the dense bank must be zero,
                    // otherwise the projection is silently dropping energy.
                    0.0
                };
                // `+ 0.0` only ever rewrites `-0.0` to `+0.0`, so stored
                // (non-zero) weights are still compared bit for bit. Outside
                // the span the dense bank may hold either signed zero,
                // depending on how `max` breaks the `-0.0 == 0.0` tie.
                assert_eq!(
                    (got + 0.0).to_bits(),
                    (want + 0.0).to_bits(),
                    "weight differs at mel {mel_idx}, bin {bin}: {got} vs {want}"
                );
            }
        }

        // Per-bin totals across all filters, as an independent check that no
        // weight was lost or double-counted.
        for (bin, dense_row) in dense.iter().enumerate() {
            let dense_total: f64 = dense_row.iter().sum();
            let sparse_total: f64 = sparse
                .filters
                .iter()
                .filter(|f| bin >= f.start_bin && bin < f.start_bin + f.len)
                .map(|f| sparse.weights[f.offset + bin - f.start_bin])
                .sum();
            // `+ 0.0` normalises the sign of zero and is a no-op for every
            // other value. Bins no filter touches sum to `-0.0` on the sparse
            // side (an empty float sum folds from the additive identity,
            // `-0.0`) and to `+0.0` on the dense side (which folds over 64
            // `+0.0` terms). That sign carries no meaning for a weight total.
            assert_eq!(
                (sparse_total + 0.0).to_bits(),
                (dense_total + 0.0).to_bits(),
                "bin {bin} totals differ: {sparse_total} vs {dense_total}"
            );
        }
    }

    /// The dense `[bin][mel]` filterbank, reproduced verbatim from the
    /// implementation the sparse bank replaced. Test-only: it exists solely as
    /// the reference `sparse_filterbank_matches_dense` compares against.
    fn dense_mel_filterbank() -> Vec<[f64; N_MELS]> {
        let mel_min = hertz_to_mel(FREQ_MIN);
        let mel_max = hertz_to_mel(FREQ_MAX);

        let mut filter_freqs = [0.0f64; N_MELS + 2];
        for (i, f) in filter_freqs.iter_mut().enumerate() {
            let mel = mel_min + (mel_max - mel_min) * i as f64 / (N_MELS + 1) as f64;
            *f = mel_to_hertz(mel);
        }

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
                let enorm = 2.0 / (filter_freqs[mel_idx + 2] - filter_freqs[mel_idx]);
                bank[bin][mel_idx] = weight * enorm;
            }
        }

        bank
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

    /// The mel front-end must be bit-identical to the committed reference.
    ///
    /// Not "close to": identical. A performance change to this code is only
    /// legitimate if it leaves the output alone, and a tolerance would let a
    /// real drift through while every stored embedding silently changed
    /// meaning. Regenerate deliberately with `CURRIA_BLESS_MEL=1` when — and
    /// only when — the front-end is *meant* to change, alongside an
    /// `ANALYZER_VERSION` bump.
    #[test]
    fn log_mel_matches_committed_fixture() {
        let extractor = MelExtractor::new();
        let (mel, frames) = extractor.log_mel(&fixture::waveform());
        assert_eq!(mel.len(), frames * N_MELS);

        if std::env::var_os("CURRIA_BLESS_MEL").is_some() {
            fixture::write(&mel);
            return;
        }

        let reference = fixture::read().unwrap_or_else(|| {
            panic!(
                "missing mel reference fixture at {}; regenerate with CURRIA_BLESS_MEL=1",
                fixture::PATH
            )
        });
        assert_eq!(
            mel.len(),
            reference.len(),
            "mel output length changed: {} vs {} reference values",
            mel.len(),
            reference.len()
        );

        // Compare raw bits, so a sign-flipped zero or a NaN cannot pass.
        if let Some((i, (got, want))) = mel
            .iter()
            .zip(reference.iter())
            .enumerate()
            .find(|(_, (a, b))| a.to_bits() != b.to_bits())
        {
            panic!(
                "mel output diverged from the fixture at value {i} \
                 (frame {}, mel bin {}): {got} vs {want}",
                i / N_MELS,
                i % N_MELS
            );
        }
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

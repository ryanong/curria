//! CLAP audio front-end: log-mel spectrogram matching HuggingFace's
//! `ClapFeatureExtractor` (`rand_trunc` path, slaney mel filters).
//!
//! Parameters are taken from `preprocessor_config.json` of
//! `laion/clap-htsat-unfused`:
//! 48 kHz, n_fft = 1024, hop = 480, 64 mel bins, 50 Hz – 14 kHz, log_mel = dB.

use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex32};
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
            Some(start) => (
                start,
                row.iter().rposition(|w| *w != 0.0).unwrap() + 1 - start,
            ),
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

/// Periodic Hann window of length `n_fft`.
fn hann_window(n_fft: usize) -> Vec<f64> {
    (0..n_fft)
        .map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / n_fft as f64).cos())
        .collect()
}

/// A short-time Fourier transform: periodic Hann window, reflect padding,
/// one-sided power spectrum in `f64`.
///
/// This is the transform the CLAP front-end below is built on, factored out so
/// that the feature estimators in [`crate::features`] consume the *same*
/// implementation rather than a second, subtly different one. They run it at
/// their own `n_fft`/`hop` — a tempogram and a CLAP mel want different time
/// resolutions — but every frame any estimator sees is windowed, padded and
/// squared by this code.
///
/// Immutable after construction and `Send + Sync`: one instance can serve
/// every thread, each carrying its own [`StftScratch`].
pub struct Stft {
    n_fft: usize,
    hop: usize,
    window: Vec<f64>,
    fft: std::sync::Arc<dyn RealToComplex<f32>>,
}

/// Scratch buffers for one in-flight transform.
///
/// Held separately from [`Stft`] so the transform stays shareable, and reused
/// across calls so a per-call padding allocation (~1.9 MB for a 10 s chunk)
/// does not recur.
pub struct StftScratch {
    padded: Vec<f32>,
    windowed: Vec<f32>,
    spectrum: Vec<Complex32>,
    fft_scratch: Vec<Complex32>,
    power: Vec<f64>,
}

impl StftScratch {
    pub fn new(n_fft: usize) -> Self {
        Self {
            padded: Vec::new(),
            windowed: vec![0.0f32; n_fft],
            spectrum: vec![Complex32::new(0.0, 0.0); n_fft / 2 + 1],
            // Large enough for any real FFT of this size; the planner's own
            // figure needs the plan, which the scratch is built without.
            fft_scratch: vec![Complex32::new(0.0, 0.0); n_fft],
            power: vec![0.0f64; n_fft / 2 + 1],
        }
    }
}

impl Stft {
    pub fn new(n_fft: usize, hop: usize) -> Self {
        let mut planner = RealFftPlanner::<f32>::new();
        Self {
            n_fft,
            hop,
            window: hann_window(n_fft),
            fft: planner.plan_fft_forward(n_fft),
        }
    }

    /// Number of one-sided frequency bins.
    pub fn n_freq_bins(&self) -> usize {
        self.n_fft / 2 + 1
    }

    /// Frequency, in hertz, of bin `bin` at `sample_rate`.
    pub fn bin_hz(&self, bin: usize, sample_rate: f64) -> f64 {
        sample_rate * bin as f64 / self.n_fft as f64
    }

    /// Reflect-pad `samples` into `scratch` and report how many frames the
    /// padded signal yields. Must be called before [`Self::power_frame`].
    ///
    /// A signal shorter than one window is zero-filled to exactly one frame.
    pub fn prepare(&self, scratch: &mut StftScratch, samples: &[f32]) -> usize {
        // `center=True` reflect padding of n_fft/2 on both sides.
        reflect_pad_into(&mut scratch.padded, samples, self.n_fft / 2);
        if scratch.padded.len() < self.n_fft {
            scratch.padded.resize(self.n_fft, 0.0);
        }
        1 + (scratch.padded.len() - self.n_fft) / self.hop
    }

    /// The one-sided power spectrum `|X|^2` of frame `frame`, truncated to the
    /// first `bins` bins.
    ///
    /// Truncation is a cost control, not an approximation: a caller that only
    /// reads bins below some frequency never pays for the rest. Values for the
    /// bins it does read are unaffected by where the truncation falls.
    pub fn power_frame<'s>(
        &self,
        scratch: &'s mut StftScratch,
        frame: usize,
        bins: usize,
    ) -> &'s [f64] {
        // `frame` is expected to be below the count `prepare` returned, so this
        // window is always in bounds and needs no per-sample bounds check.
        let start = frame * self.hop;
        let bins = bins.min(scratch.power.len());
        transform(
            &self.window,
            self.fft.as_ref(),
            &scratch.padded[start..start + self.n_fft],
            &mut scratch.windowed,
            &mut scratch.spectrum,
            &mut scratch.fft_scratch,
            &mut scratch.power,
            bins,
        );
        &scratch.power[..bins]
    }

    /// As [`Self::power_frame`], for a caller that already holds exactly one
    /// window of `n_fft` samples.
    ///
    /// This is the streaming entry point: the analysis pass frames the track
    /// itself, a packet at a time, because it cannot hold a whole 71-minute
    /// decode in memory to hand to [`Self::prepare`]. Both paths run the same
    /// [`transform`], so a frame means the same thing on either.
    pub fn power_window<'s>(
        &self,
        scratch: &'s mut StftScratch,
        window: &[f32],
        bins: usize,
    ) -> &'s [f64] {
        let bins = bins.min(scratch.power.len());
        transform(
            &self.window,
            self.fft.as_ref(),
            window,
            &mut scratch.windowed,
            &mut scratch.spectrum,
            &mut scratch.fft_scratch,
            &mut scratch.power,
            bins,
        );
        &scratch.power[..bins]
    }
}

/// Window, transform and square one frame.
///
/// A free function over borrowed pieces rather than a method, so both entry
/// points above can call it while holding disjoint parts of the same scratch.
#[allow(clippy::too_many_arguments)]
fn transform(
    window_fn: &[f64],
    fft: &dyn RealToComplex<f32>,
    samples: &[f32],
    windowed: &mut [f32],
    spectrum: &mut [Complex32],
    fft_scratch: &mut [Complex32],
    power: &mut [f64],
    bins: usize,
) {
    for ((slot, &sample), &w) in windowed.iter_mut().zip(samples).zip(window_fn) {
        *slot = (sample as f64 * w) as f32;
    }
    let scratch = &mut fft_scratch[..fft.get_scratch_len()];
    fft.process_with_scratch(windowed, spectrum, scratch)
        .expect("buffers are sized for this FFT");
    for (p, c) in power.iter_mut().zip(spectrum.iter()).take(bins) {
        *p = (c.re as f64 * c.re as f64) + (c.im as f64 * c.im as f64);
    }
}

/// Scratch buffers for one in-flight [`MelExtractor::log_mel_into`] call.
pub type MelScratch = StftScratch;

/// Reusable log-mel extractor (caches the filterbank and the shared STFT).
///
/// Immutable after construction and `Send + Sync`, so one extractor can serve
/// every thread.
pub struct MelExtractor {
    filters: MelFilterbank,
    stft: Stft,
}

impl Default for MelExtractor {
    fn default() -> Self {
        Self::new()
    }
}

impl MelExtractor {
    pub fn new() -> Self {
        Self {
            filters: mel_filterbank(),
            stft: Stft::new(N_FFT, HOP_LENGTH),
        }
    }

    /// Fresh scratch buffers sized for this extractor's transform.
    pub fn scratch() -> MelScratch {
        MelScratch::new(N_FFT)
    }

    /// Compute the log-mel spectrogram of `samples` (48 kHz mono).
    ///
    /// Returns a row-major `[frames][N_MELS]` buffer flattened into a `Vec`,
    /// in decibels, exactly as CLAP's feature extractor produces it.
    ///
    /// Allocates fresh scratch on every call. Use [`Self::log_mel_into`] when
    /// transforming several chunks in a row.
    #[cfg(test)]
    pub fn log_mel(&self, samples: &[f32]) -> (Vec<f32>, usize) {
        self.log_mel_into(&mut MelScratch::new(N_FFT), samples)
    }

    /// As [`Self::log_mel`], reusing caller-owned scratch buffers.
    pub fn log_mel_into(&self, scratch: &mut MelScratch, samples: &[f32]) -> (Vec<f32>, usize) {
        let num_frames = self.stft.prepare(scratch, samples);
        let mut out = vec![0.0f32; num_frames * N_MELS];

        for frame in 0..num_frames {
            // Only bins some mel filter actually reads are computed; above
            // 14 kHz every weight is zero, which is ~40% of the spectrum.
            let power = self
                .stft
                .power_frame(scratch, frame, self.filters.live_bins);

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
    //! `embedding::VERSION` covers the mel front-end, so a change here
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
            if phase < 0.5 {
                phase * 2.0 - 0.5
            } else {
                1.5 - phase * 2.0
            }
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
                .as_chunks::<4>()
                .0
                .iter()
                .map(|&bytes| f32::from_le_bytes(bytes))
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
    /// `embedding::VERSION` bump.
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

//! The short-time Fourier transform every spectrum in the library comes from.

use realfft::{RealFftPlanner, RealToComplex, num_complex::Complex32};

/// Periodic Hann window of length `n_fft`.
fn hann_window(n_fft: usize) -> Vec<f64> {
    (0..n_fft)
        .map(|n| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * n as f64 / n_fft as f64).cos())
        .collect()
}

/// A short-time Fourier transform: periodic Hann window, reflect padding,
/// one-sided power spectrum in `f64`.
///
/// This is the transform the CLAP front-end ([`crate::embedding::mel`]) is built on, factored out so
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

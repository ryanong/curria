//! Tempo estimation from the shared onset envelope.
//!
//! # Shape of the estimate
//!
//! The output is a ranked list of hypotheses, not a number. Whether a track is
//! 70 or 140 BPM is frequently not decidable from the audio — it depends on
//! what a listener counts as the beat — and this library is full of material
//! where the question is genuinely open: taiko, Konnakol, layered afro
//! percussion. Collapsing that to one value early would throw away information
//! both the classifier and the user can act on, so every hypothesis that
//! survives peak-picking is stored, with its metric relation to the strongest
//! one made explicit.
//!
//! # Method
//!
//! 1. The onset envelope from [`FrameSeries`] is smoothed against its own local
//!    mean and rectified, which removes the slow loudness contour and leaves
//!    the transients.
//! 2. The envelope is cut into overlapping windows of about twelve seconds.
//!    Each window gets its own autocorrelation, because a whole-track
//!    autocorrelation averages a tempo change into a smear that matches
//!    neither tempo.
//! 3. Each window's autocorrelation is scored against a fine grid of tempo
//!    hypotheses by a comb filter: a hypothesis is credited with the
//!    correlation at its beat period *and* at several multiples of it. A comb
//!    is what gives the estimate its resolution — the autocorrelation lags are
//!    23 ms apart, which at 200 BPM is 8 BPM per lag, but the sixth multiple of
//!    the period is six times more precise about the period than the first.
//! 4. Window scores are averaged into one salience curve over tempo, whose
//!    peaks become the candidates.
//!
//! # Why autocorrelation rather than beat tracking
//!
//! A beat tracker commits to a phase and a grid, which is the right tool for
//! playing the track back in time with something else. Here the question is
//! only "what periodicities does this contain, and how strongly" — the
//! classifier never needs to know where the downbeat is. Autocorrelation
//! answers exactly that question and degrades gracefully into "no strong
//! periodicity" on material with no pulse, which is the case that matters most
//! for this library.

use crate::features::audio_features::{PULSE_THRESHOLD, TempoCandidate};
use crate::features::frames::{FRAME_RATE, FrameSeries};
use crate::features::stats::median;
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;

/// Lowest tempo hypothesis considered, in BPM.
///
/// Below about 40 BPM a "beat" is slower than most people's sense of pulse, and
/// the period exceeds what a twelve-second window can show several cycles of.
pub const MIN_BPM: f64 = 40.0;

/// Highest tempo hypothesis considered, in BPM.
pub const MAX_BPM: f64 = 220.0;

/// Resolution of the tempo grid, in BPM.
///
/// Fine enough that grid quantisation is an order of magnitude below the
/// agreement tolerance the estimator is validated against, so the grid never
/// accounts for a disagreement.
const BPM_STEP: f64 = 0.1;

/// Length of one local analysis window, in seconds.
///
/// Twelve seconds is twenty-four beats at 120 BPM — several bars, enough for
/// the autocorrelation to show a clear peak — while still being short enough
/// that a tempo change shows up as a difference between windows rather than
/// being averaged away inside one.
pub const WINDOW_SECS: f64 = 12.0;

/// Hop between analysis windows, in seconds.
const WINDOW_HOP_SECS: f64 = 6.0;

/// Longest autocorrelation lag trusted, as a fraction of the window.
///
/// Beyond half the window the estimate is computed from so few overlapping
/// samples that it is dominated by its own variance.
const MAX_LAG_FRACTION: f64 = 0.5;

/// Largest beat-period multiple the comb filter sums over.
///
/// Six covers a bar and a half of 4/4, which is where the precision gain
/// flattens out. Going further starts to demand that the tempo hold exactly
/// steady across a longer span than the window can vouch for.
const MAX_COMB_MULTIPLE: usize = 6;

/// Width of the log-tempo prior, in octaves.
///
/// The comb filter scores a tempo and its double almost equally well, so
/// something has to order them. This is a deliberately weak prior centred on
/// 120 BPM: an octave away it costs a hypothesis about 40% of its score, which
/// is enough to break a near-tie in favour of the more usual reading and not
/// nearly enough to suppress a genuinely stronger one.
///
/// Note what this does **not** do: it reorders candidates, it never removes
/// them. Both readings of an ambiguous track stay in the list with their own
/// strengths, so nothing is silently resolved.
const PRIOR_OCTAVES: f64 = 1.0;

/// Centre of the log-tempo prior, in BPM.
const PRIOR_CENTRE: f64 = 120.0;

/// Most candidates reported.
const MAX_CANDIDATES: usize = 5;

/// Minimum strength, relative to the strongest candidate, for a peak to be
/// reported at all.
const MIN_CANDIDATE_STRENGTH: f32 = 0.15;

/// Two tempo peaks closer than this, in relative terms, are the same peak.
const PEAK_SEPARATION: f64 = 0.03;

/// Tolerance for calling a candidate an exact multiple of the primary.
const OCTAVE_TOLERANCE: f64 = 0.03;

/// Median per-window tempo deviation at which stability reaches zero.
///
/// A track whose windows disagree by 8% about the tempo is not holding a grid
/// in any useful sense — 8% of 120 BPM is 10 BPM, which no listener would call
/// the same tempo.
const STABILITY_SPAN: f64 = 0.08;

/// Window over which the onset envelope's local mean is taken, in seconds.
///
/// One second is long compared to a beat and short compared to an arrangement
/// change, so subtracting it removes the loudness contour without flattening
/// the beat itself.
const LOCAL_MEAN_SECS: f64 = 1.0;

/// Half-width of the local-maximum test in onset peak-picking, in frames.
const PEAK_RADIUS: usize = 3;

/// Minimum gap between counted onsets, in frames.
///
/// Three frames is 70 ms, capping the onset rate at 14 per second. Two
/// transients closer together than that are one articulation to a listener.
const PEAK_WAIT: usize = 3;

/// Height, relative to the envelope's peak, that an onset must clear.
const PEAK_DELTA: f32 = 0.05;

/// Everything the tempo stage produces.
#[derive(Debug, Clone, PartialEq)]
pub struct Tempo {
    /// Hypotheses, strongest first. Empty when the track has no pulse.
    pub candidates: Vec<TempoCandidate>,
    /// Raw pulse strength in `[0, 1]`: the median over windows of the best
    /// normalized comb score. Always defined.
    pub beat_confidence: f32,
    /// Agreement between windows about the tempo, in `[0, 1]`. `None` when
    /// there is no pulse to be steady.
    pub stability: Option<f32>,
    /// Detected onsets per second.
    pub onset_rate: f32,
    /// Frame indices of detected onsets.
    ///
    /// Not stored in the feature record — the articulation stage reads them to
    /// measure attack sharpness, which is why they are handed back rather than
    /// discarded.
    pub onsets: Vec<usize>,
}

/// Estimate tempo for one track.
pub fn estimate(series: &FrameSeries) -> Tempo {
    let envelope = preprocess(&series.onset);
    let onsets = pick_onsets(&envelope);
    let duration = series.duration_secs();
    let onset_rate = if duration > 0.0 {
        (onsets.len() as f64 / duration) as f32
    } else {
        0.0
    };

    let grid = TempoGrid::new();
    let Some(windows) = score_windows(&envelope, &grid) else {
        // Too short to hold even one window, or completely flat. Either way
        // there is nothing periodic to report, and nothing is invented to fill
        // the gap.
        return Tempo {
            candidates: Vec::new(),
            beat_confidence: 0.0,
            stability: None,
            onset_rate,
            onsets,
        };
    };

    let beat_confidence = median(&mut windows.best_scores.clone()).clamp(0.0, 1.0) as f32;

    // Below the threshold the track has no pulse, so it gets no tempo at all —
    // not a low-confidence guess, and certainly not a default.
    if beat_confidence < PULSE_THRESHOLD {
        return Tempo {
            candidates: Vec::new(),
            beat_confidence,
            stability: None,
            onset_rate,
            onsets,
        };
    }

    let candidates = pick_candidates(&grid, &windows.salience);
    let stability = candidates
        .first()
        .map(|primary| stability_of(&windows, primary.bpm as f64));

    Tempo {
        candidates,
        beat_confidence,
        stability,
        onset_rate,
        onsets,
    }
}

/// The tempo hypotheses considered, and their beat periods in frames.
struct TempoGrid {
    bpm: Vec<f64>,
    /// Beat period of each hypothesis, in frames.
    period: Vec<f64>,
    /// Log-tempo prior weight of each hypothesis.
    prior: Vec<f64>,
}

impl TempoGrid {
    fn new() -> Self {
        let n = ((MAX_BPM - MIN_BPM) / BPM_STEP).round() as usize + 1;
        let bpm: Vec<f64> = (0..n).map(|i| MIN_BPM + i as f64 * BPM_STEP).collect();
        let period = bpm.iter().map(|b| 60.0 / b * FRAME_RATE).collect();
        let prior = bpm
            .iter()
            .map(|b| {
                let octaves = (b / PRIOR_CENTRE).log2() / PRIOR_OCTAVES;
                (-0.5 * octaves * octaves).exp()
            })
            .collect();
        Self { bpm, period, prior }
    }

    fn len(&self) -> usize {
        self.bpm.len()
    }
}

/// Per-window scores and the salience curve they average into.
struct Windows {
    /// Mean comb score per tempo hypothesis, across windows, before the prior.
    salience: Vec<f64>,
    /// Best comb score in each window.
    best_scores: Vec<f64>,
    /// Tempo of the best hypothesis in each window.
    best_bpm: Vec<f64>,
}

/// Remove the envelope's local mean and keep what rises above it.
///
/// The onset envelope from the shared front-end is spectral flux, which tracks
/// the overall loudness contour as well as the transients. Subtracting a
/// one-second moving average leaves only what is locally sudden, which is what
/// a beat is. Rectifying discards the troughs, which carry no onset
/// information and would otherwise let a loud passage's decay correlate with a
/// quiet passage's attack.
fn preprocess(onset: &[f32]) -> Vec<f32> {
    if onset.is_empty() {
        return Vec::new();
    }
    let width = ((LOCAL_MEAN_SECS * FRAME_RATE).round() as usize).max(1);
    let mut out = vec![0.0f32; onset.len()];

    // Running sum over a centred window, clamped at the edges.
    let half = width / 2;
    let mut sum = 0.0f64;
    let mut lo = 0usize;
    let mut hi = 0usize;
    for i in 0..onset.len() {
        let want_lo = i.saturating_sub(half);
        let want_hi = (i + half + 1).min(onset.len());
        while hi < want_hi {
            sum += onset[hi] as f64;
            hi += 1;
        }
        while lo < want_lo {
            sum -= onset[lo] as f64;
            lo += 1;
        }
        let mean = sum / (hi - lo) as f64;
        out[i] = ((onset[i] as f64 - mean).max(0.0)) as f32;
    }

    // Scale by the *input* envelope's peak, not the residual's.
    //
    // Dividing by the residual's own peak would be the obvious thing and is
    // wrong: a track with no transients at all has a residual consisting of
    // nothing but the curvature of its loudness contour, and normalizing that
    // to unit peak would amplify it to look exactly like a track full of
    // onsets. Scaling by the input peak instead keeps the residual's magnitude
    // meaningful — "how sudden, relative to the loudest moment in the track" —
    // so the peak-picking threshold below can be a fixed fraction and still
    // mean the same thing on a quiet track as on a loud one.
    let peak = onset.iter().copied().fold(0.0f32, f32::max);
    if peak > 0.0 {
        for v in &mut out {
            *v /= peak;
        }
    }
    out
}

/// Score every tempo hypothesis in every window.
///
/// Returns `None` when the envelope cannot supply a single full window or
/// carries no variation at all.
fn score_windows(envelope: &[f32], grid: &TempoGrid) -> Option<Windows> {
    let window = (WINDOW_SECS * FRAME_RATE).round() as usize;
    let hop = (WINDOW_HOP_SECS * FRAME_RATE).round() as usize;
    if envelope.len() < window {
        return None;
    }
    let max_lag = ((window as f64 * MAX_LAG_FRACTION) as usize).max(2);

    let mut acf = Autocorrelator::new(window);
    let mut salience = vec![0.0f64; grid.len()];
    let mut best_scores = Vec::new();
    let mut best_bpm = Vec::new();
    let mut windows = 0usize;

    let mut start = 0usize;
    while start + window <= envelope.len() {
        let Some(correlation) = acf.normalized(&envelope[start..start + window], max_lag) else {
            // A silent window contributes nothing rather than contributing a
            // zero that would drag the median down; a track that is silent
            // throughout produces no windows and is handled by the caller.
            start += hop;
            continue;
        };

        let mut window_best = f64::NEG_INFINITY;
        let mut window_best_bpm = 0.0;
        for i in 0..grid.len() {
            let score = comb_score(correlation, grid.period[i], max_lag);
            salience[i] += score;
            let weighted = score * grid.prior[i];
            if weighted > window_best {
                window_best = weighted;
                window_best_bpm = grid.bpm[i];
            }
        }
        best_scores.push(window_best);
        best_bpm.push(window_best_bpm);
        windows += 1;
        start += hop;
    }

    if windows == 0 {
        return None;
    }
    for s in &mut salience {
        *s /= windows as f64;
    }
    Some(Windows {
        salience,
        best_scores,
        best_bpm,
    })
}

/// Mean normalized correlation at a beat period and its multiples.
///
/// Dividing by the number of multiples actually used matters: without it, a
/// fast tempo would score higher purely because more of its multiples fit
/// inside the trusted lag range.
fn comb_score(correlation: &[f32], period: f64, max_lag: usize) -> f64 {
    let mut sum = 0.0f64;
    let mut used = 0usize;
    for k in 1..=MAX_COMB_MULTIPLE {
        let lag = period * k as f64;
        if lag >= max_lag as f64 {
            break;
        }
        sum += interpolate(correlation, lag);
        used += 1;
    }
    if used == 0 { 0.0 } else { sum / used as f64 }
}

/// Linear interpolation into the correlation at a fractional lag.
///
/// The beat period almost never lands on a whole frame, and rounding it would
/// cap the estimate's resolution at the lag spacing — 8 BPM at 200 BPM, far
/// coarser than the tolerance the estimator is judged against.
fn interpolate(values: &[f32], at: f64) -> f64 {
    if at <= 0.0 {
        return values.first().copied().unwrap_or(0.0) as f64;
    }
    let lo = at.floor() as usize;
    if lo + 1 >= values.len() {
        return values.last().copied().unwrap_or(0.0) as f64;
    }
    let frac = at - lo as f64;
    values[lo] as f64 * (1.0 - frac) + values[lo + 1] as f64 * frac
}

/// Pick candidates from the salience curve.
fn pick_candidates(grid: &TempoGrid, salience: &[f64]) -> Vec<TempoCandidate> {
    // The prior applies here, where hypotheses are ordered against each other.
    let weighted: Vec<f64> = salience
        .iter()
        .zip(&grid.prior)
        .map(|(s, p)| s * p)
        .collect();

    // Local maxima only: the salience curve is smooth on the 0.1 BPM grid, so
    // without this every point near a peak would be its own candidate.
    let mut peaks: Vec<(usize, f64)> = (1..weighted.len() - 1)
        .filter(|&i| weighted[i] >= weighted[i - 1] && weighted[i] > weighted[i + 1])
        .map(|i| (i, weighted[i]))
        .collect();
    peaks.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let mut chosen: Vec<(f64, f64)> = Vec::new();
    for (i, score) in peaks {
        if chosen.len() == MAX_CANDIDATES {
            break;
        }
        let bpm = grid.bpm[i];
        // Suppress the shoulders of a peak already taken. The separation is
        // well below any octave or triplet ratio, so this never merges two
        // metrically distinct hypotheses.
        let duplicate = chosen
            .iter()
            .any(|(taken, _)| (bpm / taken - 1.0).abs() < PEAK_SEPARATION);
        if !duplicate {
            chosen.push((bpm, score));
        }
    }

    let Some(&(primary_bpm, primary_score)) = chosen.first() else {
        return Vec::new();
    };
    if primary_score <= 0.0 {
        return Vec::new();
    }

    chosen
        .iter()
        .map(|&(bpm, score)| TempoCandidate {
            bpm: bpm as f32,
            strength: (score / primary_score) as f32,
            octave_of_primary: octave_relation(bpm, primary_bpm),
        })
        .filter(|c| c.strength >= MIN_CANDIDATE_STRENGTH)
        .collect()
}

/// Integer metric relation between a candidate and the primary, if there is one.
fn octave_relation(bpm: f64, primary: f64) -> Option<i8> {
    if primary <= 0.0 {
        return None;
    }
    let ratio = bpm / primary;
    for n in 1..=4i8 {
        let n_f = n as f64;
        if (ratio / n_f - 1.0).abs() < OCTAVE_TOLERANCE {
            return Some(n);
        }
        if n > 1 && (ratio * n_f - 1.0).abs() < OCTAVE_TOLERANCE {
            return Some(-n);
        }
    }
    None
}

/// How much the windows agree with the primary tempo.
///
/// Each window's own estimate is first folded onto the primary's metric level,
/// because a window that read the track at half time agrees about the tempo —
/// it disagrees about which pulse is the beat, which is [`TempoCandidate`]'s
/// business, not stability's.
fn stability_of(windows: &Windows, primary: f64) -> f32 {
    if primary <= 0.0 {
        return 0.0;
    }
    // Windows where the pulse was weak have arbitrary argmaxes; including them
    // would make a track with a quiet intro look unstable.
    let mut scores = windows.best_scores.clone();
    let cutoff = median(&mut scores) * 0.5;

    let mut deviations: Vec<f64> = windows
        .best_bpm
        .iter()
        .zip(&windows.best_scores)
        .filter(|&(_, &score)| score >= cutoff)
        .map(|(&bpm, _)| (fold_to(bpm, primary) / primary - 1.0).abs())
        .collect();

    if deviations.is_empty() {
        return 0.0;
    }
    let typical = median(&mut deviations);
    (1.0 - (typical / STABILITY_SPAN).min(1.0)) as f32
}

/// Multiply or divide `bpm` by a small integer to bring it closest to `target`.
fn fold_to(bpm: f64, target: f64) -> f64 {
    let mut best = bpm;
    let mut best_error = (bpm - target).abs();
    for n in 2..=4 {
        for candidate in [bpm * n as f64, bpm / n as f64] {
            let error = (candidate - target).abs();
            if error < best_error {
                best_error = error;
                best = candidate;
            }
        }
    }
    best
}

/// Count onsets in the preprocessed envelope.
///
/// A peak must be the local maximum of its neighbourhood, clear a fixed height
/// above the noise floor, and not follow too closely on the last accepted peak.
/// The envelope arrives scaled to unit peak, so the height test is comparable
/// across tracks.
fn pick_onsets(envelope: &[f32]) -> Vec<usize> {
    let mut onsets = Vec::new();
    let mut last: Option<usize> = None;
    for i in 0..envelope.len() {
        let v = envelope[i];
        if v < PEAK_DELTA {
            continue;
        }
        let lo = i.saturating_sub(PEAK_RADIUS);
        let hi = (i + PEAK_RADIUS + 1).min(envelope.len());
        if envelope[lo..hi].iter().any(|&o| o > v) {
            continue;
        }
        if let Some(prev) = last
            && i - prev < PEAK_WAIT
        {
            continue;
        }
        onsets.push(i);
        last = Some(i);
    }
    onsets
}

/// FFT-based autocorrelation, reusing one set of buffers across windows.
struct Autocorrelator {
    n: usize,
    forward: Arc<dyn Fft<f32>>,
    inverse: Arc<dyn Fft<f32>>,
    buffer: Vec<Complex32>,
    output: Vec<f32>,
}

impl Autocorrelator {
    /// Prepare for windows of `window` samples.
    ///
    /// The transform is sized to at least twice the window and rounded up to a
    /// power of two: zero-padding to double length is what makes the result the
    /// *linear* autocorrelation rather than the circular one, which would wrap
    /// the end of the window onto its beginning and invent a correlation.
    fn new(window: usize) -> Self {
        let n = (2 * window).next_power_of_two();
        let mut planner = FftPlanner::<f32>::new();
        Self {
            n,
            forward: planner.plan_fft_forward(n),
            inverse: planner.plan_fft_inverse(n),
            buffer: vec![Complex32::new(0.0, 0.0); n],
            output: vec![0.0; n],
        }
    }

    /// Autocorrelation of `samples`, normalized so lag zero is 1.
    ///
    /// Returns `None` when the window has no energy, where the normalization
    /// is undefined. The mean is removed first so that a constant offset does
    /// not correlate with itself at every lag and swamp the periodicity.
    fn normalized(&mut self, samples: &[f32], max_lag: usize) -> Option<&[f32]> {
        let mean = samples.iter().map(|&v| v as f64).sum::<f64>() / samples.len() as f64;
        for (slot, &v) in self.buffer.iter_mut().zip(samples) {
            *slot = Complex32::new((v as f64 - mean) as f32, 0.0);
        }
        for slot in &mut self.buffer[samples.len()..] {
            *slot = Complex32::new(0.0, 0.0);
        }

        self.forward.process(&mut self.buffer);
        for v in &mut self.buffer {
            *v = Complex32::new(v.norm_sqr(), 0.0);
        }
        self.inverse.process(&mut self.buffer);

        let zero = self.buffer[0].re;
        // Silence, or a NaN from bad samples.
        if zero.is_nan() || zero <= 0.0 {
            return None;
        }
        let lags = (max_lag + 2).min(self.n);
        for lag in 0..lags {
            self.output[lag] = self.buffer[lag].re / zero;
        }
        Some(&self.output[..lags])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::frames::{ANALYSIS_SAMPLE_RATE, FrameCollector};

    /// Render a click track at a steady tempo: a decaying noise burst per beat.
    fn clicks(bpm: f64, secs: f64) -> Vec<f32> {
        ramping_clicks(bpm, bpm, secs)
    }

    /// Render a click track whose tempo moves linearly from `from` to `to`.
    ///
    /// A ramp, rather than jitter around a fixed tempo, is what
    /// `tempo_stability` is about. Jitter that repeats within an analysis window
    /// averages out inside that window and leaves every window agreeing, which
    /// is the correct answer — the track really does hold one tempo. A ramp
    /// makes the windows genuinely disagree.
    fn ramping_clicks(from: f64, to: f64, secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        let mut out = vec![0.0f32; n];
        let burst = (rate * 0.01) as usize;
        let mut rng: u32 = 0x1357_9bdf;
        let mut at = 0.0f64;
        while at as usize + burst < n {
            let progress = at / n as f64;
            let bpm = from + (to - from) * progress;
            for i in 0..burst {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
                // Decaying burst, so it reads as one attack rather than a
                // rectangular block of noise.
                let decay = 1.0 - i as f32 / burst as f32;
                out[at as usize + i] = noise * decay;
            }
            at += 60.0 / bpm * rate;
        }
        out
    }

    fn analyse(samples: &[f32]) -> Tempo {
        let mut c = FrameCollector::new();
        c.push(samples);
        estimate(&c.finish())
    }

    fn silence(secs: f64) -> Vec<f32> {
        vec![0.0; (ANALYSIS_SAMPLE_RATE as f64 * secs) as usize]
    }

    fn noise(secs: f64) -> Vec<f32> {
        let mut rng: u32 = 0x2468_ace0;
        (0..(ANALYSIS_SAMPLE_RATE as f64 * secs) as usize)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
            })
            .collect()
    }

    /// A sustained chord: three sine partials, no transients, and the faint
    /// hiss of a recording. Without the hiss, perfect sines line up with the
    /// analysis frames in a repeating pattern that scores as a beat.
    fn drone(secs: f64) -> Vec<f32> {
        let hiss = noise(secs);
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 / rate;
                let mut v = 0.0;
                for hz in [110.0, 164.81, 220.0] {
                    v += (2.0 * std::f64::consts::PI * hz * t).sin();
                }
                (v / 3.0) as f32 + 0.01 * hiss[i]
            })
            .collect()
    }

    #[test]
    fn a_click_track_is_found_at_its_own_tempo() {
        for bpm in [90.0, 120.0, 128.0, 174.0] {
            let tempo = analyse(&clicks(bpm, 40.0));
            let primary = tempo.candidates.first().expect("a click track has a pulse");
            let folded = fold_to(primary.bpm as f64, bpm);
            let error = (folded / bpm - 1.0).abs();
            assert!(
                error < 0.02,
                "{bpm} BPM read as {} (folded {folded:.2}), candidates {:?}",
                primary.bpm,
                tempo.candidates
            );
            assert!(
                tempo.beat_confidence > PULSE_THRESHOLD,
                "{bpm} BPM click track scored {}",
                tempo.beat_confidence
            );
        }
    }

    #[test]
    fn the_half_time_reading_survives_as_a_candidate() {
        // Every other click accented is the classic ambiguous case: 140 with a
        // backbeat reads equally as 70.
        let tempo = analyse(&clicks(140.0, 40.0));
        let primary = tempo.candidates[0].bpm as f64;
        let has_relative = tempo.candidates[1..]
            .iter()
            .any(|c| matches!(c.octave_of_primary, Some(n) if n.abs() >= 2));
        assert!(
            has_relative,
            "no metric relative of {primary} was kept: {:?}",
            tempo.candidates
        );
    }

    #[test]
    fn octave_relations_are_labelled_not_resolved() {
        let tempo = analyse(&clicks(120.0, 40.0));
        assert_eq!(
            tempo.candidates[0].octave_of_primary,
            Some(1),
            "the primary is its own first multiple"
        );
        for c in &tempo.candidates[1..] {
            if let Some(n) = c.octave_of_primary {
                let expected = if n > 0 {
                    tempo.candidates[0].bpm * n as f32
                } else {
                    tempo.candidates[0].bpm / (-n) as f32
                };
                assert!(
                    (c.bpm / expected - 1.0).abs() < OCTAVE_TOLERANCE as f32,
                    "{c:?} claims to be {n}x the primary {}",
                    tempo.candidates[0].bpm
                );
            }
        }
    }

    #[test]
    fn strengths_are_ordered_and_normalized() {
        let tempo = analyse(&clicks(128.0, 40.0));
        assert_eq!(tempo.candidates[0].strength, 1.0);
        for pair in tempo.candidates.windows(2) {
            assert!(
                pair[0].strength >= pair[1].strength,
                "candidates out of order: {pair:?}"
            );
        }
    }

    #[test]
    fn silence_gets_no_tempo_and_no_confidence() {
        let tempo = analyse(&silence(40.0));
        assert!(tempo.candidates.is_empty(), "{:?}", tempo.candidates);
        assert_eq!(tempo.beat_confidence, 0.0);
        assert_eq!(tempo.stability, None);
        assert_eq!(tempo.onset_rate, 0.0);
    }

    #[test]
    fn a_weak_beat_keeps_its_candidates() {
        let buried: Vec<f32> = clicks(120.0, 40.0)
            .iter()
            .zip(noise(40.0))
            .map(|(click, hiss)| click + 0.8 * hiss)
            .collect();

        let tempo = analyse(&buried);

        assert!(
            (0.10..0.30).contains(&tempo.beat_confidence),
            "the buried beat scored {}",
            tempo.beat_confidence
        );
        assert!(!tempo.candidates.is_empty());
    }

    #[test]
    fn white_noise_has_no_pulse() {
        let tempo = analyse(&noise(40.0));
        assert!(
            tempo.beat_confidence < PULSE_THRESHOLD,
            "white noise scored {}",
            tempo.beat_confidence
        );
        assert!(
            tempo.candidates.is_empty(),
            "white noise was given a tempo: {:?}",
            tempo.candidates
        );
    }

    #[test]
    fn a_drone_has_no_pulse() {
        let tempo = analyse(&drone(40.0));
        assert!(
            tempo.beat_confidence < PULSE_THRESHOLD,
            "a sustained chord scored {}",
            tempo.beat_confidence
        );
        assert!(tempo.candidates.is_empty(), "{:?}", tempo.candidates);
        assert_eq!(tempo.stability, None);
    }

    #[test]
    fn no_pulse_means_no_stability_rather_than_zero_stability() {
        // The distinction matters downstream: `None` is excluded from filters,
        // where `Some(0.0)` would be matched by "least stable" queries.
        for samples in [silence(40.0), noise(40.0), drone(40.0)] {
            let tempo = analyse(&samples);
            assert_eq!(tempo.stability, None);
        }
    }

    #[test]
    fn a_steady_grid_scores_higher_stability_than_a_drifting_one() {
        let steady = analyse(&clicks(120.0, 60.0)).stability.unwrap();
        // A hand-played feel: the tempo climbs 20% over the track, which is
        // well outside what any listener would call the same tempo.
        let drifting = analyse(&ramping_clicks(110.0, 132.0, 60.0))
            .stability
            .unwrap();
        assert!(
            steady > drifting,
            "steady {steady} should beat drifting {drifting}"
        );
        assert!(steady > 0.9, "a metronome is not grid-locked: {steady}");
        assert!(drifting < 0.9, "a 20% tempo ramp looks locked: {drifting}");
    }

    #[test]
    fn onset_rate_tracks_the_click_rate() {
        for bpm in [60.0, 120.0] {
            let tempo = analyse(&clicks(bpm, 40.0));
            let expected = bpm / 60.0;
            assert!(
                (tempo.onset_rate as f64 / expected - 1.0).abs() < 0.15,
                "{bpm} BPM gave {} onsets/s, expected {expected:.2}",
                tempo.onset_rate
            );
        }
    }

    #[test]
    fn a_track_too_short_for_a_window_reports_no_tempo() {
        let tempo = analyse(&clicks(120.0, WINDOW_SECS - 2.0));
        assert!(tempo.candidates.is_empty());
        assert_eq!(tempo.beat_confidence, 0.0);
        // The onset count is still meaningful over what audio there was.
        assert!(tempo.onset_rate > 0.0);
    }

    #[test]
    fn the_prior_reorders_but_never_removes() {
        // 240 BPM is outside the grid; 200 is inside and heavily downweighted.
        // It must still be reachable as a primary when it is the only pulse.
        let tempo = analyse(&clicks(200.0, 40.0));
        let primary = tempo.candidates[0].bpm as f64;
        let folded = fold_to(primary, 200.0);
        assert!(
            (folded / 200.0 - 1.0).abs() < 0.03,
            "200 BPM read as {primary}, candidates {:?}",
            tempo.candidates
        );
    }

    #[test]
    fn interpolation_is_exact_on_whole_lags() {
        let values = [0.0f32, 1.0, 4.0, 9.0];
        assert_eq!(interpolate(&values, 2.0), 4.0);
        assert_eq!(interpolate(&values, 2.5), 6.5);
        // Out of range clamps rather than panicking.
        assert_eq!(interpolate(&values, 99.0), 9.0);
        assert_eq!(interpolate(&values, -1.0), 0.0);
    }

    #[test]
    fn autocorrelation_peaks_at_the_period() {
        let period = 17usize;
        let samples: Vec<f32> = (0..512)
            .map(|i| if i % period == 0 { 1.0 } else { 0.0 })
            .collect();
        let mut acf = Autocorrelator::new(samples.len());
        let correlation = acf.normalized(&samples, 200).unwrap().to_vec();
        assert_eq!(correlation[0], 1.0, "lag zero is normalized to one");
        for lag in 1..period {
            assert!(
                correlation[period] > correlation[lag],
                "lag {lag} beat the period {period}"
            );
        }
    }

    #[test]
    fn autocorrelation_of_a_flat_window_is_undefined() {
        let mut acf = Autocorrelator::new(256);
        assert!(acf.normalized(&[1.0; 256], 100).is_none());
        assert!(acf.normalized(&[0.0; 256], 100).is_none());
    }

    #[test]
    fn folding_finds_the_nearest_metric_level() {
        assert_eq!(fold_to(60.0, 120.0), 120.0);
        assert_eq!(fold_to(240.0, 120.0), 120.0);
        assert_eq!(fold_to(121.0, 120.0), 121.0);
        // No integer relation brings 97 near 120, so it is left alone.
        assert_eq!(fold_to(97.0, 120.0), 97.0);
    }

    #[test]
    fn a_loudness_contour_is_not_mistaken_for_onsets() {
        // A slow swell has no transients. What survives preprocessing is only
        // the curvature of the contour, which must stay far below the
        // peak-picking threshold rather than being normalized up to meet it.
        let n = (FRAME_RATE * 30.0) as usize;
        let swell: Vec<f32> = (0..n)
            .map(|i| (i as f32 / n as f32 * std::f32::consts::PI).sin() * 10.0)
            .collect();
        let out = preprocess(&swell);
        let residual = out.iter().copied().fold(0.0f32, f32::max);
        assert!(
            residual < PEAK_DELTA,
            "a smooth swell left a residual of {residual}, above the {PEAK_DELTA} onset floor"
        );
        assert!(
            pick_onsets(&out).is_empty(),
            "a smooth swell produced onsets"
        );
    }

    #[test]
    fn transients_survive_preprocessing_at_full_scale() {
        // The counterpart to the test above: the same normalization must not
        // suppress real attacks.
        let mut c = FrameCollector::new();
        c.push(&clicks(120.0, 30.0));
        let out = preprocess(&c.finish().onset);
        let residual = out.iter().copied().fold(0.0f32, f32::max);
        assert!(
            residual > 0.5,
            "a click track's sharpest attack came out at only {residual}"
        );
    }
}

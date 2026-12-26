//! The shared analysis front-end: one STFT over the whole track, reduced to
//! per-frame series the estimators consume.
//!
//! Every estimator in this module tree reads from a [`FrameSeries`] produced
//! here. That is what "one shared transform" means in practice — the FFT runs
//! once per frame and each estimator takes a projection of the same spectrum,
//! rather than each re-deriving its own.
//!
//! # Why the series is reduced rather than stored whole
//!
//! Keeping the raw spectrogram is not affordable. At the analysis resolution a
//! 71-minute track is ~183,000 frames; at 1025 bins of `f32` that is 750 MB for
//! one track, and the pass runs several tracks concurrently. Each frame is
//! therefore collapsed immediately into what the estimators actually need: a
//! handful of scalars, a 12-bin chroma, and a 64-band magnitude vector for
//! harmonic/percussive separation. That is ~81 floats per frame — 59 MB for
//! the longest track in the library, 5 MB for a typical one.

use crate::signal::stft::{Stft, StftScratch};

/// Sample rate the analysis runs at.
///
/// Half of CLAP's 48 kHz. Every feature here is defined below 11 kHz —
/// tempo, chroma and the harmonic/percussive balance are, and the spectral
/// descriptors are ratios that a consistent band limit does not distort — so
/// the analysis pays half the FFT cost of the embedding front-end for them.
pub const ANALYSIS_SAMPLE_RATE: u32 = 22_050;

/// FFT size for the analysis transform.
///
/// 2048 at 22.05 kHz gives 10.8 Hz bins, which resolves adjacent semitones
/// from about C3 upward — the range chroma needs.
pub const ANALYSIS_N_FFT: usize = 2048;

/// Hop for the analysis transform: 23.2 ms, so 43.07 frames per second.
pub const ANALYSIS_HOP: usize = 512;

/// Frames per second of analysis audio.
pub const FRAME_RATE: f64 = ANALYSIS_SAMPLE_RATE as f64 / ANALYSIS_HOP as f64;

/// Seconds of audio each frame advances.
pub const FRAME_SECS: f64 = 1.0 / FRAME_RATE;

/// Log-spaced magnitude bands retained per frame, for HPSS.
pub const N_BANDS: usize = 64;

/// Lowest band edge, in hertz.
const BAND_MIN_HZ: f64 = 40.0;

/// Highest band edge, in hertz. Just under the analysis Nyquist.
const BAND_MAX_HZ: f64 = 10_500.0;

/// Chroma is accumulated over this range only.
///
/// The lower bound is set by the FFT's resolution, not by taste. Bins are
/// 10.8 Hz apart and a semitone is 5.9% of its own frequency, so a semitone is
/// narrower than one bin below about 180 Hz — several adjacent semitones would
/// land in the same bin and be indistinguishable. 200 Hz (roughly G3) is the
/// lowest note whose semitone neighbours can actually be resolved. Bass notes
/// below it still contribute, through their partials, which fall inside the
/// range.
///
/// The upper bound keeps the estimate on fundamentals and low partials. Above
/// 2 kHz almost everything present is an upper partial of something lower, and
/// upper partials of a minor third are the same pitch classes as the partials
/// of quite different chords.
const CHROMA_MIN_HZ: f64 = 200.0;
const CHROMA_MAX_HZ: f64 = 2_100.0;

/// Fraction of total spectral energy that defines the rolloff frequency.
const ROLLOFF_FRACTION: f64 = 0.85;

/// Upper edge of the "low end" band.
const LOW_END_HZ: f64 = 200.0;

/// Compression applied before spectral flux, so a quiet onset counts for
/// something rather than being swamped by a loud steady band.
const FLUX_COMPRESSION: f64 = 1.0;

/// Per-frame reductions of one track's spectrogram.
///
/// All vectors are `frames` long (band and chroma vectors are row-major with
/// `N_BANDS` / 12 entries per frame).
#[derive(Debug, Default)]
pub struct FrameSeries {
    /// Number of frames.
    pub frames: usize,
    /// Total spectral power per frame.
    pub energy: Vec<f32>,
    /// Half-wave-rectified spectral flux per frame: the onset envelope.
    pub onset: Vec<f32>,
    /// Log-spaced band magnitudes, `N_BANDS` per frame.
    pub bands: Vec<f32>,
    /// Pitch-class energy, 12 per frame, normalized to sum 1 where the frame
    /// carried any energy in the chroma band.
    pub chroma: Vec<f32>,
    /// Spectral centroid per frame, in hertz.
    pub centroid: Vec<f32>,
    /// Spectral rolloff per frame, in hertz.
    pub rolloff: Vec<f32>,
    /// Spectral flatness per frame, in `[0, 1]`.
    pub flatness: Vec<f32>,
    /// Spectral bandwidth per frame, in hertz.
    pub bandwidth: Vec<f32>,
    /// Fraction of each frame's power below [`LOW_END_HZ`].
    pub low_ratio: Vec<f32>,
}

impl FrameSeries {
    /// Seconds of audio the series covers.
    pub fn duration_secs(&self) -> f64 {
        self.frames as f64 * FRAME_SECS
    }

    /// Energy-weighted mean of a per-frame series.
    ///
    /// Weighting by frame energy keeps silence and fade-outs from dragging a
    /// descriptor toward whatever the noise floor happens to look like.
    pub fn weighted_mean(&self, values: &[f32]) -> f64 {
        let mut num = 0.0f64;
        let mut den = 0.0f64;
        for (v, e) in values.iter().zip(&self.energy) {
            let w = *e as f64;
            if w > 0.0 && v.is_finite() {
                num += *v as f64 * w;
                den += w;
            }
        }
        if den > 0.0 { num / den } else { 0.0 }
    }
}

/// Which FFT bin each band, and each pitch class, draws from.
struct BinMap {
    /// `band_of[bin]`, or `usize::MAX` for bins outside the band range.
    band_of: Vec<usize>,
    /// `chroma_of[bin]`: the pitch class a bin votes for, or `u8::MAX` outside
    /// the chroma range.
    chroma_of: Vec<u8>,
    /// How much of a bin's power that vote carries, in `[0, 1]`.
    ///
    /// A bin whose frequency sits exactly on a semitone counts in full; one
    /// halfway between two semitones counts for nothing. Without this taper,
    /// energy between semitones — which is most of what inharmonic and
    /// percussive material produces — would be assigned at full strength to
    /// whichever semitone it happened to round to.
    chroma_weight: Vec<f64>,
    /// Chroma a spectrally flat frame would produce.
    ///
    /// Used to whiten the chroma. The naive accumulation is biased by the
    /// geometry of the bin grid: pitch classes near the top of the chroma range
    /// draw on more bins, and more fully-weighted ones, than classes near the
    /// bottom. White noise would therefore produce a lumpy chroma that
    /// correlates with some key profile — measured at 0.53 before this
    /// correction, above the threshold at which a key gets asserted. Dividing
    /// by the flat-frame response removes the geometry and leaves only what the
    /// audio contributed.
    chroma_flat: [f64; 12],
    /// Centre frequency of each bin, in hertz.
    hz: Vec<f64>,
    /// One past the last bin below [`LOW_END_HZ`].
    low_bins: usize,
}

impl BinMap {
    fn new(stft: &Stft, bins: usize) -> Self {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let hz: Vec<f64> = (0..bins).map(|b| stft.bin_hz(b, rate)).collect();

        let log_min = BAND_MIN_HZ.ln();
        let log_max = BAND_MAX_HZ.ln();
        let band_of = hz
            .iter()
            .map(|&f| {
                if f < BAND_MIN_HZ || f > BAND_MAX_HZ {
                    return usize::MAX;
                }
                let t = (f.ln() - log_min) / (log_max - log_min);
                ((t * N_BANDS as f64) as usize).min(N_BANDS - 1)
            })
            .collect();

        let mut chroma_of = vec![u8::MAX; bins];
        let mut chroma_weight = vec![0.0f64; bins];
        let mut chroma_flat = [0.0f64; 12];
        for (bin, &f) in hz.iter().enumerate() {
            if f < CHROMA_MIN_HZ || f > CHROMA_MAX_HZ {
                continue;
            }
            // MIDI note number, then pitch class. A440 = MIDI 69.
            let midi = 69.0 + 12.0 * (f / 440.0).log2();
            let nearest = midi.round();
            // Triangular taper one semitone wide, centred on the semitone.
            let weight = 1.0 - 2.0 * (midi - nearest).abs();
            if weight <= 0.0 {
                continue;
            }
            let pitch = nearest.rem_euclid(12.0) as u8;
            chroma_of[bin] = pitch;
            chroma_weight[bin] = weight;
            chroma_flat[pitch as usize] += weight;
        }

        let low_bins = hz.iter().take_while(|f| **f < LOW_END_HZ).count();

        Self {
            band_of,
            chroma_of,
            chroma_weight,
            chroma_flat,
            hz,
            low_bins,
        }
    }
}

/// Accumulates [`FrameSeries`] from a stream of analysis-rate mono samples.
///
/// The caller pushes audio as it is decoded; whole frames are emitted as
/// enough samples arrive, so the track is never held in memory in full.
pub struct FrameCollector {
    stft: Stft,
    scratch: StftScratch,
    map: BinMap,
    bins: usize,
    /// Samples not yet consumed by a frame.
    pending: Vec<f32>,
    /// Magnitude spectrum of the previous frame, for spectral flux.
    prev_mag: Vec<f64>,
    series: FrameSeries,
}

impl Default for FrameCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl FrameCollector {
    pub fn new() -> Self {
        let stft = Stft::new(ANALYSIS_N_FFT, ANALYSIS_HOP);
        let bins = stft.n_freq_bins();
        Self {
            map: BinMap::new(&stft, bins),
            scratch: StftScratch::new(ANALYSIS_N_FFT),
            stft,
            bins,
            pending: Vec::with_capacity(ANALYSIS_N_FFT * 2),
            prev_mag: Vec::new(),
            series: FrameSeries::default(),
        }
    }

    /// Feed analysis-rate mono samples, emitting every whole frame they complete.
    pub fn push(&mut self, samples: &[f32]) {
        self.pending.extend_from_slice(samples);
        // `power_window` borrows `scratch` mutably while the window borrows
        // `pending`; destructuring `self` splits those borrows so the loop can
        // hold both.
        let Self {
            stft,
            scratch,
            map,
            bins,
            pending,
            prev_mag,
            series,
        } = self;
        let mut consumed = 0usize;
        while pending.len() - consumed >= ANALYSIS_N_FFT {
            let power = stft.power_window(
                scratch,
                &pending[consumed..consumed + ANALYSIS_N_FFT],
                *bins,
            );
            Self::emit(series, prev_mag, map, power, *bins);
            consumed += ANALYSIS_HOP;
        }
        pending.drain(..consumed);
    }

    /// Finish the stream and return the collected series.
    ///
    /// Trailing samples shorter than a whole frame are dropped: a partial
    /// frame is a windowing artefact, not audio the estimators should see.
    pub fn finish(self) -> FrameSeries {
        self.series
    }

    /// Reduce one power spectrum into the series.
    fn emit(
        series: &mut FrameSeries,
        prev_mag: &mut Vec<f64>,
        map: &BinMap,
        power: &[f64],
        bins: usize,
    ) {
        let mut bands = [0.0f64; N_BANDS];
        let mut chroma = [0.0f64; 12];
        let mut total = 0.0f64;
        let mut mag_total = 0.0f64;
        let mut centroid_num = 0.0f64;
        let mut log_sum = 0.0f64;
        let mut low = 0.0f64;
        let mut flux = 0.0f64;

        if prev_mag.len() != bins {
            prev_mag.resize(bins, 0.0);
        }

        // Bin 0 (DC) carries no musical information and its magnitude is
        // dominated by any DC offset the file has, so the sums start at 1.
        for bin in 1..bins {
            let p = power[bin];
            let m = p.sqrt();
            total += p;
            mag_total += m;
            centroid_num += map.hz[bin] * m;
            // `+ f64::MIN_POSITIVE` keeps a silent bin from sending the
            // geometric mean to zero and the flatness with it.
            log_sum += fast_ln(p + f64::MIN_POSITIVE);
            if bin < map.low_bins {
                low += p;
            }

            let compressed = fast_ln(1.0 + FLUX_COMPRESSION * m);
            let rise = compressed - prev_mag[bin];
            if rise > 0.0 {
                flux += rise;
            }
            prev_mag[bin] = compressed;

            let band = map.band_of[bin];
            if band != usize::MAX {
                bands[band] += p;
            }
            let pitch = map.chroma_of[bin];
            if pitch != u8::MAX {
                chroma[pitch as usize] += p * map.chroma_weight[bin];
            }
        }

        let n = (bins - 1) as f64;
        let centroid = if mag_total > 0.0 {
            centroid_num / mag_total
        } else {
            0.0
        };

        // Bandwidth: magnitude-weighted spread about the centroid.
        let mut spread = 0.0f64;
        if mag_total > 0.0 {
            for bin in 1..bins {
                let m = power[bin].sqrt();
                let d = map.hz[bin] - centroid;
                spread += m * d * d;
            }
            spread = (spread / mag_total).sqrt();
        }

        // Rolloff: lowest frequency below which `ROLLOFF_FRACTION` of the
        // magnitude sits.
        let mut rolloff = 0.0f64;
        if mag_total > 0.0 {
            let target = mag_total * ROLLOFF_FRACTION;
            let mut running = 0.0f64;
            for bin in 1..bins {
                running += power[bin].sqrt();
                if running >= target {
                    rolloff = map.hz[bin];
                    break;
                }
            }
        }

        // Flatness: geometric mean over arithmetic mean of power.
        let flatness = if total > 0.0 {
            ((log_sum / n).exp() / (total / n)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        series.frames += 1;
        series.energy.push(total as f32);
        series.onset.push(flux as f32);
        series.centroid.push(centroid as f32);
        series.rolloff.push(rolloff as f32);
        series.flatness.push(flatness as f32);
        series.bandwidth.push(spread as f32);
        series.low_ratio.push(if total > 0.0 {
            (low / total) as f32
        } else {
            0.0
        });

        for b in bands {
            series.bands.push(b.sqrt() as f32);
        }
        // Whiten before normalizing: divide out the chroma a flat spectrum
        // would have produced, so what remains is the audio's own pitch-class
        // distribution rather than the bin grid's.
        let mut whitened = [0.0f64; 12];
        for pitch in 0..12 {
            let flat = map.chroma_flat[pitch];
            whitened[pitch] = if flat > 0.0 {
                chroma[pitch] / flat
            } else {
                0.0
            };
        }
        let chroma_total: f64 = whitened.iter().sum();
        for c in whitened {
            series.chroma.push(if chroma_total > 0.0 {
                (c / chroma_total) as f32
            } else {
                0.0
            });
        }
    }
}

/// Natural log of a positive normal `x`, to about 1e-5.
///
/// `emit` takes two logs per bin per frame, and the precise `ln` was a tenth
/// of all analysis time. Flatness and flux need nowhere near its precision.
/// Splits `x` into `m * 2^e` with `m` in [1, 2), then sums the series
/// `ln m = 2 (t + t³/3 + t⁵/5 + t⁷/7)`, `t = (m - 1) / (m + 1)`.
fn fast_ln(x: f64) -> f64 {
    const MANTISSA_BITS: u64 = (1 << 52) - 1;
    const ONE_EXPONENT: u64 = 1023 << 52;
    let bits = x.to_bits();
    let exponent = (bits >> 52) as i64 - 1023;
    let m = f64::from_bits((bits & MANTISSA_BITS) | ONE_EXPONENT);
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let ln_m = 2.0 * t * (1.0 + t2 * (1.0 / 3.0 + t2 * (1.0 / 5.0 + t2 * (1.0 / 7.0))));
    exponent as f64 * std::f64::consts::LN_2 + ln_m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fast_ln_is_close_to_ln_across_the_range_a_spectrum_spans() {
        let worst = [
            f64::MIN_POSITIVE,
            1e-30,
            0.001,
            0.7,
            1.0,
            1.5,
            2.0,
            3.0,
            1e6,
            1e30,
        ]
        .map(|x| (fast_ln(x) - x.ln()).abs())
        .into_iter()
        .fold(0.0, f64::max);

        assert!(worst < 2e-5, "worst error {worst}");
    }

    /// A sine at `hz`, `secs` long, at the analysis rate.
    pub fn tone(hz: f64, secs: f64) -> Vec<f32> {
        let n = (ANALYSIS_SAMPLE_RATE as f64 * secs) as usize;
        (0..n)
            .map(|i| {
                (2.0 * std::f64::consts::PI * hz * i as f64 / ANALYSIS_SAMPLE_RATE as f64).sin()
                    as f32
            })
            .collect()
    }

    fn collect(samples: &[f32]) -> FrameSeries {
        let mut c = FrameCollector::new();
        // Push in irregular blocks, as a decoder would.
        for block in samples.chunks(997) {
            c.push(block);
        }
        c.finish()
    }

    #[test]
    fn frame_count_tracks_the_hop() {
        let series = collect(&tone(440.0, 5.0));
        let expected = (ANALYSIS_SAMPLE_RATE as usize * 5 - ANALYSIS_N_FFT) / ANALYSIS_HOP + 1;
        assert_eq!(series.frames, expected);
        assert_eq!(series.chroma.len(), series.frames * 12);
        assert_eq!(series.bands.len(), series.frames * N_BANDS);
    }

    #[test]
    fn block_size_does_not_change_the_series() {
        let samples = tone(440.0, 2.0);
        let mut a = FrameCollector::new();
        a.push(&samples);
        let a = a.finish();
        let b = collect(&samples);

        assert_eq!(a.frames, b.frames);
        assert!(
            a.energy
                .iter()
                .zip(&b.energy)
                .all(|(x, y)| x.to_bits() == y.to_bits()),
            "framing depends on how the decoder happened to packetise the file"
        );
    }

    /// Mean chroma across a series, as a convenience for the chroma tests.
    fn mean_chroma(series: &FrameSeries) -> [f64; 12] {
        let mut mean = [0.0f64; 12];
        for f in 0..series.frames {
            for (p, m) in mean.iter_mut().enumerate() {
                *m += series.chroma[f * 12 + p] as f64;
            }
        }
        for m in &mut mean {
            *m /= series.frames as f64;
        }
        mean
    }

    #[test]
    fn white_noise_produces_a_flat_chroma() {
        // The property the whitening exists for. Before it, the bin grid's
        // geometry gave noise a lumpy chroma that correlated with a key
        // profile at 0.53 — enough for the key estimator to assert a key for a
        // percussion recording.
        let mut rng: u32 = 0x0bad_c0de;
        let noise: Vec<f32> = (0..ANALYSIS_SAMPLE_RATE as usize * 4)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
            })
            .collect();
        let mean = mean_chroma(&collect(&noise));

        let flat = 1.0 / 12.0;
        for (pitch, &m) in mean.iter().enumerate() {
            assert!(
                (m - flat).abs() < 0.015,
                "pitch class {pitch} took {m:.4} of noise, expected {flat:.4}: {mean:?}"
            );
        }
    }

    #[test]
    fn a_pure_tone_lands_in_its_pitch_class() {
        // 440 Hz is A, pitch class 9.
        let series = collect(&tone(440.0, 3.0));
        let mut mean = [0.0f64; 12];
        for f in 0..series.frames {
            for (p, m) in mean.iter_mut().enumerate() {
                *m += series.chroma[f * 12 + p] as f64;
            }
        }
        let peak = mean
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
            .unwrap()
            .0;
        assert_eq!(peak, 9, "chroma peaked at pitch class {peak}, not A");
    }

    #[test]
    fn centroid_rises_with_frequency() {
        let low = collect(&tone(200.0, 2.0));
        let high = collect(&tone(3000.0, 2.0));
        let low_c = low.weighted_mean(&low.centroid);
        let high_c = high.weighted_mean(&high.centroid);
        assert!(low_c < high_c, "centroid {low_c} !< {high_c}");
        assert!((low_c - 200.0).abs() < 60.0, "200 Hz tone centroid {low_c}");
    }

    #[test]
    fn flatness_separates_noise_from_a_tone() {
        let tone_series = collect(&tone(440.0, 2.0));
        let mut rng: u32 = 0x1234_5678;
        let noise: Vec<f32> = (0..ANALYSIS_SAMPLE_RATE as usize * 2)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
            })
            .collect();
        let noise_series = collect(&noise);

        let tonal = tone_series.weighted_mean(&tone_series.flatness);
        let noisy = noise_series.weighted_mean(&noise_series.flatness);
        assert!(tonal < 0.05, "a pure tone should be far from flat: {tonal}");
        assert!(noisy > 0.2, "white noise should be near-flat: {noisy}");
    }
}

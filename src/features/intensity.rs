//! Intensity over the length of a track: how loud and how busy each sixtieth
//! of it is, on one scale shared by every track.
//!
//! For showing and comparing songs, never a classifier input. It has its own
//! [`INTENSITY_VERSION`] so it can be retuned without making training refuse
//! the library's other features.

use std::ops::Range;

use crate::features::frames::{ANALYSIS_N_FFT, FRAME_SECS, FrameSeries};

/// Version of the intensity formula. Bump it whenever the curve of unchanged
/// audio would change; the next analysis pass then measures every track again.
///
/// History:
/// - `1`: half loudness, half onset rate, in 60 parts
pub const INTENSITY_VERSION: i64 = 1;

/// Parts every track is divided into, whatever its length.
pub const INTENSITY_PARTS: usize = 60;

/// Level at which a part starts to count as loud, in dBFS.
const QUIETEST_DB: f64 = -41.0;

/// Decibels above [`QUIETEST_DB`] at which loudness counts in full.
const LOUDNESS_SPAN_DB: f64 = 33.0;

/// Onsets per second at which busyness counts in full.
const BUSIEST_ONSET_RATE: f64 = 10.0;

/// Mean square of the Hann window the analysis frames are weighted by.
const WINDOW_POWER: f64 = 0.375;

/// A track's intensity from start to end, each part from 0 to 100.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntensityCurve {
    parts: [f32; INTENSITY_PARTS],
}

impl IntensityCurve {
    pub fn new(parts: [f32; INTENSITY_PARTS]) -> Self {
        Self { parts }
    }

    pub fn parts(&self) -> &[f32; INTENSITY_PARTS] {
        &self.parts
    }

    /// The track's overall intensity: the mean of its parts.
    pub fn overall(&self) -> f32 {
        self.parts.iter().sum::<f32>() / INTENSITY_PARTS as f32
    }
}

/// Measure a track's curve from its frames and the tempo stage's onsets,
/// given as ascending frame indices. The series must hold at least one frame.
pub(crate) fn estimate(series: &FrameSeries, onsets: &[usize]) -> IntensityCurve {
    IntensityCurve::new(std::array::from_fn(|part| {
        let frames = frames_of_part(part, series.frames);
        let loudness = loudness_share(&series.energy[frames.clone()]);
        let busyness = busyness_share(onsets, &frames);
        (100.0 * (0.5 * loudness + 0.5 * busyness)) as f32
    }))
}

/// The frames a part covers. Parts of a track with fewer frames than parts
/// share frames, so that none is empty.
fn frames_of_part(part: usize, frames: usize) -> Range<usize> {
    let start = part * frames / INTENSITY_PARTS;
    let end = (part + 1) * frames / INTENSITY_PARTS;
    start..end.max(start + 1)
}

/// How loud the frames are, from 0 to 1. Silence is negative infinity
/// decibels, which clamps to 0.
fn loudness_share(energy: &[f32]) -> f64 {
    let mean_energy = energy.iter().map(|&e| e as f64).sum::<f64>() / energy.len() as f64;
    let level_db = 10.0 * mean_square(mean_energy).log10();
    ((level_db - QUIETEST_DB) / LOUDNESS_SPAN_DB).clamp(0.0, 1.0)
}

/// Mean square of the samples behind a frame's spectral energy, by Parseval's
/// theorem: the energy covers half the spectrum of a windowed frame.
fn mean_square(energy: f64) -> f64 {
    let fft_size = ANALYSIS_N_FFT as f64;
    2.0 * energy / (fft_size * fft_size * WINDOW_POWER)
}

/// How many onsets per second start in the frames, from 0 to 1.
fn busyness_share(onsets: &[usize], frames: &Range<usize>) -> f64 {
    let first = onsets.partition_point(|&onset| onset < frames.start);
    let past_last = onsets.partition_point(|&onset| onset < frames.end);
    let secs = frames.len() as f64 * FRAME_SECS;
    ((past_last - first) as f64 / secs / BUSIEST_ONSET_RATE).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::frames::{ANALYSIS_HOP, ANALYSIS_SAMPLE_RATE, FrameCollector};
    use crate::features::tempo;
    use std::f64::consts::PI;

    fn curve_of(samples: &[f32]) -> IntensityCurve {
        let mut collector = FrameCollector::new();
        collector.push(samples);
        let series = collector.finish();
        estimate(&series, &tempo::estimate(&series).onsets)
    }

    /// A 440 Hz sine with the given peak amplitude.
    fn tone(amplitude: f64, secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        (0..(secs * rate) as usize)
            .map(|i| (amplitude * (2.0 * PI * 440.0 * i as f64 / rate).sin()) as f32)
            .collect()
    }

    fn noise(secs: f64) -> Vec<f32> {
        let mut state = 1u32;
        (0..(secs * ANALYSIS_SAMPLE_RATE as f64) as usize)
            .map(|_| {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (state as f64 / u32::MAX as f64 - 0.5) as f32
            })
            .collect()
    }

    /// Short noise bursts, eight per second.
    fn drums(secs: f64) -> Vec<f32> {
        let gap = ANALYSIS_SAMPLE_RATE as usize / 8;
        noise(secs)
            .into_iter()
            .enumerate()
            .map(|(i, s)| if i % gap < gap / 4 { s } else { 0.0 })
            .collect()
    }

    #[test]
    fn silence_has_no_intensity() {
        let curve = curve_of(&vec![0.0; ANALYSIS_SAMPLE_RATE as usize * 60]);

        assert_eq!(curve.parts(), &[0.0; INTENSITY_PARTS]);
        assert_eq!(curve.overall(), 0.0);
    }

    #[test]
    fn a_silent_stretch_has_no_intensity_within_a_loud_track() {
        let mut samples = drums(30.0);
        samples.extend(vec![0.0; ANALYSIS_SAMPLE_RATE as usize * 30]);

        let curve = curve_of(&samples);

        assert!(curve.parts()[0] > 0.0);
        assert_eq!(curve.parts()[31..], [0.0; 29]);
    }

    #[test]
    fn steady_noise_is_level_from_start_to_end() {
        let curve = curve_of(&noise(60.0));

        let lowest = curve.parts()[1..].iter().copied().fold(f32::MAX, f32::min);
        let highest = curve.parts()[1..].iter().copied().fold(f32::MIN, f32::max);
        assert!(
            highest - lowest < 2.0,
            "steady noise ranged from {lowest} to {highest}"
        );
    }

    #[test]
    fn a_steady_tone_scores_half_its_share_of_the_loudness_range() {
        // -24.5 dBFS RMS is halfway up the loudness range; a tone has no
        // onsets, so loudness's half is all it scores.
        let amplitude = 10f64.powf(-24.5 / 20.0) * 2f64.sqrt();

        let curve = curve_of(&tone(amplitude, 60.0));

        assert!(
            (curve.parts()[30] - 25.0).abs() < 0.5,
            "read {}",
            curve.parts()[30]
        );
    }

    #[test]
    fn a_track_that_builds_ends_more_intense_than_it_starts() {
        let mut samples = tone(0.05, 30.0);
        samples.extend(drums(30.0));

        let curve = curve_of(&samples);

        let quietest_drums = curve.parts()[31..].iter().copied().fold(f32::MAX, f32::min);
        let loudest_tone = curve.parts()[1..29]
            .iter()
            .copied()
            .fold(f32::MIN, f32::max);
        assert!(
            quietest_drums > loudest_tone + 20.0,
            "{loudest_tone} then {quietest_drums}"
        );
    }

    #[test]
    fn a_track_with_fewer_frames_than_parts_still_fills_every_part() {
        let ten_frames = ANALYSIS_N_FFT + 9 * ANALYSIS_HOP;

        let curve = curve_of(&tone(1.0, 1.0)[..ten_frames]);

        assert!(
            curve
                .parts()
                .iter()
                .all(|part| (1.0..=100.0).contains(part)),
            "{curve:?}"
        );
    }

    #[test]
    fn overall_intensity_is_the_mean_of_the_parts() {
        let mut parts = [20.0; INTENSITY_PARTS];
        parts[..30].fill(40.0);

        assert_eq!(IntensityCurve::new(parts).overall(), 30.0);
    }
}

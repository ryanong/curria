//! Intensity over the length of a track: how percussive, bright, restless
//! and busy each sixtieth of it is, lifted where it is louder than the rest of
//! the track, on one scale shared by every track. [`MeasuredIntensity`] then
//! moves the curve to the whole track's level.
//!
//! For showing and comparing songs, never a classifier input. It has its own
//! [`INTENSITY_VERSION`] so it can be retuned without making training refuse
//! the library's other features.

use crate::features::frames::FrameSeries;
use crate::features::harmonic_percussive::HarmonicPercussive;
use crate::features::intensity_ingredients::{PartIngredients, ingredients};
use crate::features::intensity_level::{LevelIngredients, MeasuredIntensity};

/// Version of the intensity formula. Bump it whenever the curve of unchanged
/// audio would change; the next analysis pass then measures every track again.
///
/// History:
/// - `1`: half loudness, half onset rate, in 60 parts
/// - `2`: percussive share, brightness, fluctuation and onset rate, swung by
///   loudness against the rest of the track; a track's volume no longer counts
/// - `3`: onsets picked from flux taken with a faster, approximate logarithm
/// - `4`: stored with what sets the whole track's level, and a sounding part is
///   never 0
pub const INTENSITY_VERSION: i64 = 4;

/// Parts every track is divided into, whatever its length.
pub const INTENSITY_PARTS: usize = 60;

const PERCUSSIVE_WEIGHT: f64 = 0.35;
const BRIGHTNESS_WEIGHT: f64 = 0.25;
const FLUCTUATION_WEIGHT: f64 = 0.20;
const ONSETS_WEIGHT: f64 = 0.20;

/// How far a part's loudness against the track's average moves its score.
const LOUDNESS_SWING: f64 = 0.35;

/// Score above which the scale bends, so the most intense tracks keep their
/// differences instead of all reaching 100.
const KNEE: f64 = 0.7;

/// The least a sounding part scores, so that 0 always means silence.
const QUIETEST_SOUND: f64 = 0.001;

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

/// Measure a track's intensity from its frames, its crest factor and the tempo
/// stage's onsets, given as ascending frame indices. The series must hold at
/// least one frame.
pub(crate) fn estimate(
    series: &FrameSeries,
    split: &HarmonicPercussive,
    onsets: &[usize],
    crest_factor: f32,
) -> MeasuredIntensity {
    let parts = ingredients(series, &split.percussive_shares, onsets);
    let average_level = average_relative_level(&parts);
    let curve = IntensityCurve::new(std::array::from_fn(|part| {
        score(&parts[part], average_level)
    }));
    let level = LevelIngredients {
        percussive: mean_of(&parts, |part| part.percussive),
        onsets: mean_of(&parts, |part| part.onsets),
        crest_factor: f64::from(crest_factor),
    };
    MeasuredIntensity::new(curve, level)
}

fn mean_of(parts: &[PartIngredients], ingredient: impl Fn(&PartIngredients) -> f64) -> f64 {
    parts.iter().map(ingredient).sum::<f64>() / parts.len() as f64
}

/// The mean relative level of the track's sounding parts.
fn average_relative_level(parts: &[PartIngredients]) -> f64 {
    let sounding: Vec<f64> = parts
        .iter()
        .filter(|part| !part.silent)
        .map(|part| part.relative_level)
        .collect();
    if sounding.is_empty() {
        return 0.0;
    }
    sounding.iter().sum::<f64>() / sounding.len() as f64
}

fn score(part: &PartIngredients, average_level: f64) -> f32 {
    if part.silent {
        return 0.0;
    }
    let sound = PERCUSSIVE_WEIGHT * part.percussive
        + BRIGHTNESS_WEIGHT * part.brightness
        + FLUCTUATION_WEIGHT * part.fluctuation
        + ONSETS_WEIGHT * part.onsets;
    let swing = LOUDNESS_SWING * (part.relative_level - average_level);
    (100.0 * bend(sound + swing).clamp(QUIETEST_SOUND, 1.0)) as f32
}

/// Straight up to the knee, then easing towards 1.
pub(crate) fn bend(raw: f64) -> f64 {
    if raw <= KNEE {
        return raw;
    }
    let room = 1.0 - KNEE;
    KNEE + room * ((raw - KNEE) / room).tanh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::dynamics::DynamicsCollector;
    use crate::features::frames::{
        ANALYSIS_HOP, ANALYSIS_N_FFT, ANALYSIS_SAMPLE_RATE, FrameCollector,
    };
    use crate::features::tempo;
    use crate::features::test_audio::{drums, noise, tone};

    fn measure(samples: &[f32]) -> MeasuredIntensity {
        let mut collector = FrameCollector::new();
        collector.push(samples);
        let series = collector.finish();
        let mut dynamics = DynamicsCollector::new(ANALYSIS_SAMPLE_RATE);
        dynamics.push(samples);
        estimate(
            &series,
            &HarmonicPercussive::of(&series),
            &tempo::estimate(&series).onsets,
            dynamics.finish().crest_factor,
        )
    }

    fn curve_of(samples: &[f32]) -> IntensityCurve {
        *measure(samples).uncorrected_curve()
    }

    fn largest_difference(a: &IntensityCurve, b: &IntensityCurve) -> f32 {
        a.parts()
            .iter()
            .zip(b.parts())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max)
    }

    /// A sine whose level matches the drums'.
    fn held_notes_as_loud_as(drums: &[f32]) -> Vec<f32> {
        let rms =
            (drums.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / drums.len() as f64).sqrt();
        tone(rms * 2f64.sqrt(), 60.0)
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
    fn a_steady_low_tone_sits_near_the_bottom_of_the_scale() {
        let curve = curve_of(&tone(0.5, 60.0));

        assert!(curve.parts()[30] < 10.0, "read {}", curve.parts()[30]);
    }

    #[test]
    fn a_passage_that_gets_louder_rises() {
        let mut samples: Vec<f32> = noise(30.0).iter().map(|s| s * 0.1).collect();
        samples.extend(noise(30.0));

        let curve = curve_of(&samples);

        assert!(
            curve.parts()[45] > curve.parts()[15] + 15.0,
            "{} then {}",
            curve.parts()[15],
            curve.parts()[45]
        );
    }

    #[test]
    fn held_notes_score_below_drums_at_the_same_level() {
        let drums = drums(60.0);
        let held = held_notes_as_loud_as(&drums);

        let (held, drums) = (curve_of(&held), curve_of(&drums));

        assert!(
            held.overall() + 30.0 < drums.overall(),
            "held {} drums {}",
            held.overall(),
            drums.overall()
        );
    }

    #[test]
    fn turning_a_track_down_leaves_its_curve_unchanged() {
        let mut samples = tone(0.05, 30.0);
        samples.extend(drums(30.0));
        let quieter: Vec<f32> = samples.iter().map(|s| s * 0.25).collect();

        let (as_is, turned_down) = (curve_of(&samples), curve_of(&quieter));

        assert!(
            largest_difference(&as_is, &turned_down) <= 3.0,
            "{as_is:?}\n{turned_down:?}"
        );
    }

    #[test]
    fn turning_a_track_down_leaves_the_curve_at_its_tempo_unchanged() {
        let mut samples = tone(0.05, 30.0);
        samples.extend(drums(30.0));
        let quieter: Vec<f32> = samples.iter().map(|s| s * 0.25).collect();

        let as_is = measure(&samples).at_tempo(Some(120.0));
        let turned_down = measure(&quieter).at_tempo(Some(120.0));

        assert!(
            largest_difference(&as_is, &turned_down) <= 3.0,
            "{as_is:?}\n{turned_down:?}"
        );
    }

    #[test]
    fn held_notes_score_below_drums_at_the_same_level_and_tempo() {
        let drums = drums(60.0);
        let held = held_notes_as_loud_as(&drums);

        let held = measure(&held).at_tempo(Some(120.0)).overall();
        let drums = measure(&drums).at_tempo(Some(120.0)).overall();

        assert!(held < drums, "held {held} drums {drums}");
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

        let curve = curve_of(&noise(1.0)[..ten_frames]);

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

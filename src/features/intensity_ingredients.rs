//! What each part of a track sounds like, for its intensity: how percussive,
//! bright, fluctuating and busy it is, and how loud against the rest of the
//! track. Every ingredient compares the track with itself or is a ratio, so
//! turning the whole track up or down leaves them unchanged.

use std::ops::Range;

use crate::features::frames::{FRAME_RATE, FrameSeries};
use crate::features::intensity::INTENSITY_PARTS;

/// Percussive shares from no hits to all that counts.
const PERCUSSIVE_SPAN: (f64, f64) = (0.05, 0.45);

/// Spectral centroids from dark to bright, in hertz, on a log scale.
const BRIGHTNESS_SPAN_HZ: (f64, f64) = (400.0, 3000.0);

/// Level movement within a second, in dB, from steady to restless.
const FLUCTUATION_SPAN_DB: (f64, f64) = (0.5, 6.0);

/// Onsets per second at which busyness counts in full.
const BUSIEST_ONSET_RATE: f64 = 8.0;

/// Decibels below the track's loud parts at which a part counts as quiet.
const RELATIVE_SPAN_DB: f64 = 24.0;

/// How far below the track's loud parts a frame's level is floored, so a
/// silent frame inside a sounding part does not count as huge movement.
const FLOOR_BELOW_LOUD_DB: f64 = 60.0;

/// One part's ingredients, each from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PartIngredients {
    pub percussive: f64,
    pub brightness: f64,
    pub fluctuation: f64,
    pub onsets: f64,
    /// The part's level against the track's loud parts.
    pub relative_level: f64,
    /// The part carries no sound at all.
    pub silent: bool,
}

/// Every part's ingredients, in order. `onsets` are ascending frame indices.
pub(crate) fn ingredients(
    series: &FrameSeries,
    percussive: &[f64],
    onsets: &[usize],
) -> Vec<PartIngredients> {
    let parts: Vec<Range<usize>> = (0..INTENSITY_PARTS)
        .map(|part| frames_of_part(part, series.frames))
        .collect();
    let levels: Vec<Option<f64>> = parts
        .iter()
        .map(|frames| part_level_db(series, frames))
        .collect();
    let loud = loud_level_db(&levels);
    parts
        .iter()
        .zip(&levels)
        .map(|(frames, level)| match (level, loud) {
            (Some(level), Some(loud)) => PartIngredients {
                percussive: share_of(PERCUSSIVE_SPAN, weighted(series, frames, percussive)),
                brightness: brightness(series, frames),
                fluctuation: fluctuation(series, frames, loud - FLOOR_BELOW_LOUD_DB),
                onsets: busyness(onsets, frames),
                relative_level: ((level - (loud - RELATIVE_SPAN_DB)) / RELATIVE_SPAN_DB)
                    .clamp(0.0, 1.0),
                silent: false,
            },
            _ => PartIngredients {
                percussive: 0.0,
                brightness: 0.0,
                fluctuation: 0.0,
                onsets: 0.0,
                relative_level: 0.0,
                silent: true,
            },
        })
        .collect()
}

/// The frames a part covers. Parts of a track with fewer frames than parts
/// share frames, so that none is empty.
fn frames_of_part(part: usize, frames: usize) -> Range<usize> {
    let start = part * frames / INTENSITY_PARTS;
    let end = (part + 1) * frames / INTENSITY_PARTS;
    start..end.max(start + 1).min(frames.max(1))
}

fn decibels(energy: f64) -> f64 {
    10.0 * energy.log10()
}

/// The part's mean level, or `None` when it is silent.
fn part_level_db(series: &FrameSeries, frames: &Range<usize>) -> Option<f64> {
    let energy = series.energy.get(frames.clone())?;
    let mean = energy.iter().map(|&e| e as f64).sum::<f64>() / energy.len().max(1) as f64;
    (mean > 0.0).then(|| decibels(mean))
}

/// The level of the track's loud parts: the 90th percentile of the sounding
/// parts, so one spike does not set it.
fn loud_level_db(levels: &[Option<f64>]) -> Option<f64> {
    let mut sounding: Vec<f64> = levels.iter().flatten().copied().collect();
    if sounding.is_empty() {
        return None;
    }
    sounding.sort_by(f64::total_cmp);
    Some(sounding[(sounding.len() - 1) * 9 / 10])
}

pub(crate) fn share_of((from, to): (f64, f64), value: f64) -> f64 {
    ((value - from) / (to - from)).clamp(0.0, 1.0)
}

/// The energy-weighted mean of a per-frame value over the part.
fn weighted(series: &FrameSeries, frames: &Range<usize>, values: &[f64]) -> f64 {
    let (mut sum, mut weight) = (0.0, 0.0);
    for frame in frames.clone() {
        let energy = series.energy[frame] as f64;
        sum += energy * values[frame];
        weight += energy;
    }
    if weight > 0.0 { sum / weight } else { 0.0 }
}

fn brightness(series: &FrameSeries, frames: &Range<usize>) -> f64 {
    let centroids: Vec<f64> = series.centroid.iter().map(|&c| c as f64).collect();
    let centroid = weighted(series, frames, &centroids);
    if centroid <= 0.0 {
        return 0.0;
    }
    let (dark, bright) = BRIGHTNESS_SPAN_HZ;
    share_of((dark.ln(), bright.ln()), centroid.ln())
}

/// How much the level moves within each second of the part, averaged.
fn fluctuation(series: &FrameSeries, frames: &Range<usize>, floor_db: f64) -> f64 {
    let second = FRAME_RATE.round() as usize;
    let levels: Vec<f64> = series.energy[frames.clone()]
        .iter()
        .map(|&e| {
            if e > 0.0 {
                decibels(e as f64).max(floor_db)
            } else {
                floor_db
            }
        })
        .collect();
    let spreads: Vec<f64> = levels
        .chunks(second)
        .filter(|chunk| chunk.len() * 2 >= second || levels.len() < second)
        .map(standard_deviation)
        .collect();
    if spreads.is_empty() {
        return 0.0;
    }
    share_of(
        FLUCTUATION_SPAN_DB,
        spreads.iter().sum::<f64>() / spreads.len() as f64,
    )
}

fn standard_deviation(values: &[f64]) -> f64 {
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64).sqrt()
}

/// How many onsets per second start in the part, from 0 to 1.
fn busyness(onsets: &[usize], frames: &Range<usize>) -> f64 {
    let first = onsets.partition_point(|&onset| onset < frames.start);
    let past_last = onsets.partition_point(|&onset| onset < frames.end);
    let secs = frames.len() as f64 / FRAME_RATE;
    ((past_last - first) as f64 / secs / BUSIEST_ONSET_RATE).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::frames::FrameCollector;
    use crate::features::harmonic_percussive::HarmonicPercussive;
    use crate::features::test_audio::{drums, noise, tone};

    fn ingredients_of(series: &FrameSeries) -> Vec<PartIngredients> {
        ingredients(
            series,
            &HarmonicPercussive::of(series).percussive_shares,
            &[],
        )
    }

    fn series_of(samples: &[f32]) -> FrameSeries {
        let mut collector = FrameCollector::new();
        collector.push(samples);
        collector.finish()
    }

    fn middle(samples: &[f32]) -> PartIngredients {
        ingredients_of(&series_of(samples))[INTENSITY_PARTS / 2]
    }

    #[test]
    fn noise_bursts_are_more_percussive_than_a_held_tone() {
        let bursts = middle(&drums(60.0));
        let held = middle(&tone(0.3, 60.0));

        assert!(
            bursts.percussive > held.percussive + 0.3,
            "bursts {} held {}",
            bursts.percussive,
            held.percussive
        );
    }

    #[test]
    fn a_high_tone_is_brighter_than_a_low_one() {
        let high = middle(&crate::features::test_audio::tone_at(3000.0, 0.3, 60.0));
        let low = middle(&crate::features::test_audio::tone_at(300.0, 0.3, 60.0));

        assert!(
            high.brightness > low.brightness + 0.5,
            "{} {}",
            high.brightness,
            low.brightness
        );
    }

    #[test]
    fn drum_bursts_fluctuate_more_than_steady_noise() {
        let bursts = middle(&drums(60.0));
        let steady = middle(&noise(60.0));

        assert!(
            bursts.fluctuation > steady.fluctuation + 0.5,
            "bursts {} steady {}",
            bursts.fluctuation,
            steady.fluctuation
        );
    }

    #[test]
    fn the_louder_half_of_a_track_has_the_higher_relative_level() {
        let mut samples: Vec<f32> = noise(30.0).iter().map(|s| s * 0.1).collect();
        samples.extend(noise(30.0));

        let parts = ingredients_of(&series_of(&samples));

        assert!(parts[45].relative_level > parts[15].relative_level + 0.5);
    }

    #[test]
    fn a_silent_part_is_marked_silent() {
        let mut samples = noise(30.0);
        samples.extend(vec![
            0.0;
            30 * crate::features::frames::ANALYSIS_SAMPLE_RATE
                as usize
        ]);

        let parts = ingredients_of(&series_of(&samples));

        assert!(!parts[10].silent && parts[50].silent);
    }
}

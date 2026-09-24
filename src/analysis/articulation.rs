//! Articulation: how the energy in a track is distributed between sustained
//! tone and transient, how abruptly it arrives, and how long it takes to go.
//!
//! Three features, all read from the shared [`FrameSeries`]:
//!
//! - `hpss_ratio`, the harmonic share of total energy, from a median-filter
//!   harmonic/percussive separation over the log-spaced band magnitudes.
//! - `attack_sharpness`, the mean rate of energy rise at detected onsets, in
//!   decibels per second.
//! - `decay_time`, the median time for energy to fall 10 dB after an onset, in
//!   seconds — the tail rather than the attack.
//!
//! # Why separation happens on 64 bands rather than the full spectrum
//!
//! The textbook method median-filters the whole spectrogram. That is not
//! affordable here — the full spectrogram is never materialised, precisely
//! because it would be 750 MB for the longest track in the library. The band
//! matrix is the same picture at 64 rows instead of 1025, which is coarse for
//! *separating* audio but ample for *measuring the balance*: a sustained note
//! is still a horizontal ridge and a drum hit still a vertical one at this
//! resolution, and the ratio only needs the two to be distinguishable, not
//! reconstructable.

use crate::analysis::frames::{FRAME_RATE, FRAME_SECS, FrameSeries, N_BANDS};

/// Span of the median filter that estimates the harmonic part, in seconds.
///
/// A harmonic component is one that persists: the filter keeps what survives
/// taking a median along time. Half a second is several beats' worth of a held
/// note at any tempo and is longer than any drum hit's decay, so it separates
/// the two without needing to know the tempo.
const HARMONIC_SPAN_SECS: f64 = 0.5;

/// Span of the median filter that estimates the percussive part, in bands.
///
/// A percussive component is one that is broadband: the filter keeps what
/// survives taking a median across frequency. Bands are spaced by a factor of
/// 1.09, so nine of them span about an octave — wide enough that a tone and
/// its partials cannot fill the window, narrow enough that a drum's spectral
/// tilt is not flattened.
const PERCUSSIVE_SPAN_BANDS: usize = 9;

/// Exponent of the soft mask.
///
/// A Wiener-style mask with power 2 shares a cell's energy between the two
/// parts in proportion to the square of each estimate, which leaves ambiguous
/// cells split rather than assigned outright to whichever estimate won by a
/// hair.
const MASK_POWER: i32 = 2;

/// How far back from an onset the pre-attack level is taken, in frames.
///
/// Four frames is 93 ms. Shorter and the "before" level is already part of the
/// attack; longer and a fast passage's previous note is included, which would
/// understate the rise.
const ATTACK_LOOKBACK: usize = 4;

/// How far past an onset frame the attack's peak is looked for, in frames.
const ATTACK_LOOKAHEAD: usize = 2;

/// Drop, as a fraction of the post-onset peak energy, that defines the decay
/// time. 0.1 is 10 dB.
///
/// Ten decibels is far enough down to be well clear of the attack itself and
/// close enough to the peak to be reached before the next event in all but the
/// sparsest material, which keeps the measure defined on dense tracks as well
/// as on the drone it was built for.
const DECAY_DROP: f64 = 0.1;

/// Longest decay measured, in seconds.
///
/// Past six seconds a tail is either inaudible or has been interrupted, and an
/// unbounded search would let one fade-out at the end of a track dominate the
/// median.
const DECAY_MAX_SECS: f64 = 6.0;

/// Fewest measurable decays before a median is reported.
///
/// Below this the median is one or two events rather than a property of the
/// track, so the feature abstains instead. Five is enough for a median to mean
/// something and low enough that sparse material — a handful of bowl strikes
/// over ten minutes — still gets a reading.
const MIN_DECAYS: usize = 5;

/// Floor on the pre-attack level, relative to the track's peak frame energy.
///
/// An onset out of digital silence has an infinite rise in decibels, which is
/// true and useless. Clamping the "before" level to 60 dB below the track's
/// loudest frame caps a single such onset's contribution at the dynamic range
/// of the recording rather than at infinity.
const ATTACK_FLOOR: f64 = 1e-6;

/// Everything the articulation stage produces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Articulation {
    /// Harmonic share of total energy, in `[0, 1]`.
    pub hpss_ratio: f32,
    /// Mean energy rise at onsets, in decibels per second.
    pub attack_sharpness: f32,
    /// Median time for energy to fall [`DECAY_DROP`] after an onset, in
    /// seconds. `None` when the track has too few measurable decays for a
    /// median to describe it.
    pub decay_time: Option<f32>,
}

/// Measure articulation for one track.
///
/// `onsets` are frame indices from the tempo stage, which already picked them
/// from the same series — they are passed in rather than re-derived so the two
/// features cannot disagree about where the onsets are.
pub fn estimate(series: &FrameSeries, onsets: &[usize]) -> Articulation {
    Articulation {
        hpss_ratio: hpss_ratio(series),
        attack_sharpness: attack_sharpness(series, onsets),
        decay_time: decay_time(series, onsets),
    }
}

/// Harmonic share of total energy.
///
/// Zero when the track carries no energy at all: a silent track has no
/// harmonic energy, and reporting a half-and-half balance would be inventing a
/// measurement that was never made.
fn hpss_ratio(series: &FrameSeries) -> f32 {
    if series.frames == 0 {
        return 0.0;
    }
    let harmonic = median_over_time(series);
    let percussive = median_over_bands(series);

    let mut harmonic_energy = 0.0f64;
    let mut total = 0.0f64;
    for (cell, (&h, &p)) in harmonic.iter().zip(&percussive).enumerate() {
        let magnitude = series.bands[cell] as f64;
        let energy = magnitude * magnitude;
        if energy <= 0.0 {
            continue;
        }
        let hp = (h as f64).powi(MASK_POWER);
        let pp = (p as f64).powi(MASK_POWER);
        if hp + pp <= 0.0 {
            continue;
        }
        harmonic_energy += energy * hp / (hp + pp);
        total += energy;
    }

    if total > 0.0 {
        (harmonic_energy / total) as f32
    } else {
        0.0
    }
}

/// Median of each band along time: the harmonic estimate.
fn median_over_time(series: &FrameSeries) -> Vec<f32> {
    let span = odd_span((HARMONIC_SPAN_SECS * FRAME_RATE).round() as usize);
    let half = span / 2;
    let mut out = vec![0.0f32; series.frames * N_BANDS];
    let mut window = Vec::with_capacity(span);

    for band in 0..N_BANDS {
        for frame in 0..series.frames {
            let from = frame.saturating_sub(half);
            let to = (frame + half + 1).min(series.frames);
            window.clear();
            window.extend((from..to).map(|f| series.bands[f * N_BANDS + band]));
            out[frame * N_BANDS + band] = median(&mut window);
        }
    }
    out
}

/// Median of each frame across bands: the percussive estimate.
fn median_over_bands(series: &FrameSeries) -> Vec<f32> {
    let span = odd_span(PERCUSSIVE_SPAN_BANDS);
    let half = span / 2;
    let mut out = vec![0.0f32; series.frames * N_BANDS];
    let mut window = Vec::with_capacity(span);

    for frame in 0..series.frames {
        let base = frame * N_BANDS;
        for band in 0..N_BANDS {
            let from = band.saturating_sub(half);
            let to = (band + half + 1).min(N_BANDS);
            window.clear();
            window.extend_from_slice(&series.bands[base + from..base + to]);
            out[base + band] = median(&mut window);
        }
    }
    out
}

/// Mean rate of energy rise at onsets, in decibels per second.
///
/// Zero when no onsets were detected, which is the honest reading for material
/// with no attacks: there were no rises to average, and the feature exists to
/// say how sharp the attacks are, not to assert that some exist.
fn attack_sharpness(series: &FrameSeries, onsets: &[usize]) -> f32 {
    if onsets.is_empty() || series.frames == 0 {
        return 0.0;
    }
    let peak = series.energy.iter().copied().fold(0.0f32, f32::max) as f64;
    if peak <= 0.0 {
        return 0.0;
    }
    let floor = peak * ATTACK_FLOOR;

    let mut sum = 0.0f64;
    let mut counted = 0usize;
    for &onset in onsets {
        if onset >= series.frames {
            continue;
        }
        let from = onset.saturating_sub(ATTACK_LOOKBACK);
        let before = series.energy[from..=onset]
            .iter()
            .fold(f64::INFINITY, |m, &e| m.min(e as f64))
            .max(floor);
        let to = (onset + ATTACK_LOOKAHEAD).min(series.frames - 1);
        let after = series.energy[onset..=to]
            .iter()
            .fold(0.0f64, |m, &e| m.max(e as f64));
        if after <= before {
            continue;
        }
        // The rise is attributed to the span it was measured over, so the
        // figure is a rate rather than a level and stays comparable between
        // onsets near the start of the track, where the lookback is clipped.
        let span = ((onset - from) + (to - onset)).max(1) as f64 * FRAME_SECS;
        sum += 10.0 * (after / before).log10() / span;
        counted += 1;
    }

    if counted > 0 {
        (sum / counted as f64) as f32
    } else {
        0.0
    }
}

/// Median time for energy to fall [`DECAY_DROP`] after an onset, in seconds.
///
/// Reverberance, in effect: how long a sound hangs in the room after it is
/// made. Sustained, spacious material holds on for the better part of a second;
/// dry or busy material is down 10 dB in a quarter of that.
///
/// Each decay is cut short at the next onset, because past it the energy
/// belongs to a different event and would make the tail look longer than it is.
/// That has a useful consequence: the measure is most reliable on sparse
/// material, which is exactly where it is being asked to discriminate.
///
/// `None` below [`MIN_DECAYS`] usable events. A track with two onsets has no
/// characteristic decay, and reporting one number from one event would be a
/// guess wearing a measurement's clothes.
fn decay_time(series: &FrameSeries, onsets: &[usize]) -> Option<f32> {
    let limit = (DECAY_MAX_SECS * FRAME_RATE).round() as usize;
    let mut decays: Vec<f64> = Vec::new();

    for (n, &onset) in onsets.iter().enumerate() {
        if onset >= series.frames {
            continue;
        }
        let next = onsets.get(n + 1).copied().unwrap_or(series.frames);
        let end = next.min(onset + limit).min(series.frames);
        if end <= onset + 1 {
            continue;
        }

        let window = &series.energy[onset..end];
        let peak = window.iter().copied().fold(0.0f32, f32::max) as f64;
        if peak <= 0.0 {
            continue;
        }
        let target = peak * DECAY_DROP;

        // The first frame at or below the target, measured from the onset. A
        // tail that never gets there within the window is not counted rather
        // than being recorded as the window length, which would turn "still
        // ringing" into a specific and wrong number.
        if let Some(offset) = window.iter().position(|&e| (e as f64) <= target) {
            decays.push(offset as f64 * FRAME_SECS);
        }
    }

    if decays.len() < MIN_DECAYS {
        return None;
    }
    decays.sort_by(f64::total_cmp);
    Some(decays[decays.len() / 2] as f32)
}

/// Force a filter span to be odd and at least 1, so it can be centred.
fn odd_span(span: usize) -> usize {
    if span < 1 { 1 } else { span | 1 }
}

/// Median of a slice, which it reorders.
fn median(values: &mut [f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mid = values.len() / 2;
    values.sort_unstable_by(f32::total_cmp);
    if values.len() % 2 == 1 {
        values[mid]
    } else {
        0.5 * (values[mid - 1] + values[mid])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::frames::{ANALYSIS_SAMPLE_RATE, FrameCollector};
    use crate::analysis::tempo;

    fn analyse(samples: &[f32]) -> Articulation {
        let mut c = FrameCollector::new();
        c.push(samples);
        let series = c.finish();
        let onsets = tempo::estimate(&series).onsets;
        estimate(&series, &onsets)
    }

    /// A sustained chord: three sine tones with a couple of partials each.
    fn chord(secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 / rate;
                let mut v = 0.0;
                for f in [220.0, 277.2, 329.6] {
                    v += (2.0 * std::f64::consts::PI * f * t).sin();
                    v += 0.3 * (2.0 * std::f64::consts::PI * f * 2.0 * t).sin();
                }
                (v / 4.0) as f32
            })
            .collect()
    }

    /// Short broadband bursts with fast decay, every `period` seconds.
    fn hits(period: f64, secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        let mut rng: u32 = 0x5eed_1234;
        let step = (rate * period) as usize;
        (0..n)
            .map(|i| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
                // 30 ms exponential decay from each hit.
                let since = (i % step) as f64 / rate;
                (noise as f64 * (-since / 0.03).exp()) as f32
            })
            .collect()
    }

    /// Short broadband bursts decaying over `tail` seconds, every `period`.
    fn hits_with_tail(period: f64, tail: f64, secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        let mut rng: u32 = 0x5eed_1234;
        let step = (rate * period) as usize;
        (0..n)
            .map(|i| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0;
                let since = (i % step) as f64 / rate;
                (noise as f64 * (-since / tail).exp()) as f32
            })
            .collect()
    }

    #[test]
    fn a_long_tail_measures_longer_than_a_short_one() {
        // Same events at the same spacing; only the decay constant differs.
        // The measure must track that and nothing else.
        let dry = analyse(&hits_with_tail(2.0, 0.03, 30.0))
            .decay_time
            .expect("fifteen hits is enough for a median");
        let wet = analyse(&hits_with_tail(2.0, 0.60, 30.0))
            .decay_time
            .expect("fifteen hits is enough for a median");
        assert!(
            wet > dry * 3.0,
            "a 600 ms tail measured {wet}s against a 30 ms tail's {dry}s"
        );
    }

    #[test]
    fn a_tail_is_cut_off_at_the_next_event() {
        // A 600 ms tail sampled every 500 ms never gets to fall 10 dB before
        // the next hit arrives. The honest answer is that this track's decay
        // was not observable, not the 500 ms gap dressed up as a measurement —
        // otherwise every dense track would be credited with a tail equal to
        // its beat spacing.
        let sparse = analyse(&hits_with_tail(2.0, 0.6, 30.0)).decay_time;
        let dense = analyse(&hits_with_tail(0.5, 0.6, 30.0)).decay_time;
        assert!(sparse.is_some(), "two-second gaps leave room for a 600 ms tail");
        assert_eq!(
            dense, None,
            "a tail that never completes must abstain rather than report the gap"
        );

        // Where a decay does complete inside the gap it is reported, and it
        // cannot exceed the gap by construction.
        let short = analyse(&hits_with_tail(0.5, 0.05, 30.0))
            .decay_time
            .expect("a 50 ms tail completes easily inside a 500 ms gap");
        assert!(
            short < 0.5,
            "a decay measured inside a 500 ms gap came out at {short}s"
        );
    }

    #[test]
    fn too_few_events_yields_no_decay_time_rather_than_a_guess() {
        let mut c = FrameCollector::new();
        c.push(&hits_with_tail(2.0, 0.3, 30.0));
        let series = c.finish();

        // Four onsets is below MIN_DECAYS: one event's tail is not the
        // track's, so nothing is reported.
        let few: Vec<usize> = (0..MIN_DECAYS - 1).map(|i| i * 100).collect();
        assert_eq!(decay_time(&series, &few), None);
        assert_eq!(decay_time(&series, &[]), None);
    }

    #[test]
    fn a_sustained_chord_is_harmonic_dominant() {
        let a = analyse(&chord(12.0));
        assert!(
            a.hpss_ratio > 0.6,
            "a held chord scored {} on the harmonic axis",
            a.hpss_ratio
        );
    }

    #[test]
    fn drum_hits_are_percussive_dominant() {
        let a = analyse(&hits(0.5, 12.0));
        assert!(
            a.hpss_ratio < 0.4,
            "broadband hits scored {} on the harmonic axis",
            a.hpss_ratio
        );
    }

    #[test]
    fn the_two_cases_are_separated_by_a_wide_margin() {
        // The absolute thresholds above are a judgement; the ordering is the
        // property. A change that compressed the two toward each other would
        // pass both tests above and still ruin the feature.
        let harmonic = analyse(&chord(12.0)).hpss_ratio;
        let percussive = analyse(&hits(0.5, 12.0)).hpss_ratio;
        assert!(
            harmonic - percussive > 0.3,
            "held chord {harmonic} against drum hits {percussive}"
        );
    }

    #[test]
    fn attacks_are_sharper_than_a_sustained_tone() {
        let sustained = analyse(&chord(12.0));
        let struck = analyse(&hits(0.5, 12.0));
        assert!(
            struck.attack_sharpness > sustained.attack_sharpness,
            "hits {} are not sharper than a held chord {}",
            struck.attack_sharpness,
            sustained.attack_sharpness
        );
        assert!(
            struck.attack_sharpness > 50.0,
            "a struck attack measured only {} dB/s",
            struck.attack_sharpness
        );
    }

    #[test]
    fn a_track_with_no_onsets_has_no_attack_sharpness() {
        // Not "a low value from somewhere": the mean of no attacks is zero by
        // definition, and nothing is substituted for it.
        let mut c = FrameCollector::new();
        c.push(&chord(8.0));
        let series = c.finish();
        assert_eq!(attack_sharpness(&series, &[]), 0.0);
    }

    #[test]
    fn silence_reports_no_harmonic_energy_and_no_attacks() {
        let a = analyse(&vec![0.0f32; ANALYSIS_SAMPLE_RATE as usize * 8]);
        assert_eq!(a.hpss_ratio, 0.0);
        assert_eq!(a.attack_sharpness, 0.0);
        assert_eq!(a.decay_time, None, "silence has no tail to measure");
    }

    #[test]
    fn an_empty_series_does_not_panic() {
        let a = estimate(&FrameSeries::default(), &[]);
        assert_eq!(a.hpss_ratio, 0.0);
        assert_eq!(a.attack_sharpness, 0.0);
        assert_eq!(a.decay_time, None);
    }

    #[test]
    fn the_median_handles_both_parities() {
        assert_eq!(median(&mut [3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&mut [4.0, 1.0, 3.0, 2.0]), 2.5);
        assert_eq!(median(&mut []), 0.0);
    }

    #[test]
    fn filter_spans_are_odd_so_they_can_be_centred() {
        assert_eq!(odd_span(0), 1);
        assert_eq!(odd_span(8), 9);
        assert_eq!(odd_span(9), 9);
    }
}

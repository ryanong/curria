//! Loudness and dynamics, measured from the audio.
//!
//! Three features — `lufs`, `crest_factor` and `dynamic_range` — computed by
//! the gated loudness method of ITU-R BS.1770-4 and EBU Tech 3342. No loudness
//! tag is ever consulted: `iTunNORM` and its relatives are written by whatever
//! tool last touched the file, with no record of how, which makes them a
//! provenance signal rather than an audio one. That is exactly the class of
//! feature this change exists to remove.
//!
//! # Why the meter runs on the analysis stream
//!
//! The samples are mono at 22.05 kHz, not the file's own rate and channel
//! count, because they are the stream the rest of the analysis already
//! produces and decoding a second time for loudness alone would double the
//! cost of the pass. Two consequences, both accepted deliberately:
//!
//! - **Band limit.** Everything above 11 kHz is absent. K-weighting's shelf
//!   sits at 1.7 kHz and the energy above 11 kHz in recorded music is a
//!   fraction of a decibel of the total, so the effect on the reading is far
//!   below the differences between tracks that the feature exists to capture.
//! - **Downmix.** BS.1770 sums channel energies; a mono downmix sums channel
//!   *amplitudes* first, which agrees for correlated channels and reads up to
//!   3 dB lower for uncorrelated ones. The measurement is therefore a mono
//!   loudness, consistently so for every track, and is comparable across the
//!   library even where it differs from a broadcast meter's figure.
//!
//! Absolute agreement with a certified meter is not the goal and is not
//! claimed. Ordering tracks by loudness and dynamic range is.

use std::f64::consts::PI;

/// Length of one gating block, in seconds (BS.1770-4).
const BLOCK_SECS: f64 = 0.4;

/// Hop between gating blocks, in seconds: 75% overlap, as the standard requires.
const BLOCK_HOP_SECS: f64 = 0.1;

/// Length of one loudness-range block, in seconds (EBU Tech 3342).
const RANGE_BLOCK_SECS: f64 = 3.0;

/// Hop between loudness-range blocks, in seconds.
const RANGE_HOP_SECS: f64 = 1.0;

/// Offset in the block loudness formula, from BS.1770-4.
const LOUDNESS_OFFSET: f64 = -0.691;

/// Absolute gate, in LUFS. Blocks quieter than this are not measured.
const ABSOLUTE_GATE: f64 = -70.0;

/// Relative gate for integrated loudness, in LU below the ungated mean.
const RELATIVE_GATE: f64 = -10.0;

/// Relative gate for loudness range, in LU. Wider than the integrated gate
/// because the range is *about* the quiet parts, which a 10 LU gate would cut.
const RANGE_GATE: f64 = -20.0;

/// Percentiles of the gated block distribution that bound the loudness range.
const RANGE_LOW_PERCENTILE: f64 = 10.0;
const RANGE_HIGH_PERCENTILE: f64 = 95.0;

/// Reported loudness for a track with nothing above the absolute gate.
///
/// Digital silence has a loudness of negative infinity, which is true and
/// unusable in a feature vector. The standard defines no measurement below the
/// absolute gate, so the gate itself is the floor: the value means "at or
/// below the measurement floor", not "measured at -70".
const LUFS_FLOOR: f32 = ABSOLUTE_GATE as f32;

/// Everything the dynamics stage produces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dynamics {
    /// Integrated loudness, LUFS.
    pub lufs: f32,
    /// Peak-to-RMS ratio over the whole track, in decibels.
    pub crest_factor: f32,
    /// Loudness range, in LU: the spread between the quiet and loud parts.
    pub dynamic_range: f32,
}

/// One biquad section in transposed direct form II.
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    s1: f64,
    s2: f64,
}

impl Biquad {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0,
            b1,
            b2,
            a1,
            a2,
            s1: 0.0,
            s2: 0.0,
        }
    }

    /// The high-shelf that models a head's response to a frontal source.
    ///
    /// Coefficients follow the analog prototype BS.1770 specifies, evaluated
    /// at the given rate by the bilinear transform rather than copied from the
    /// standard's 48 kHz table — the analysis runs at 22.05 kHz, where the
    /// tabulated coefficients would place the shelf at the wrong frequency.
    fn k_shelf(rate: f64) -> Self {
        const F0: f64 = 1681.974450955533;
        const GAIN_DB: f64 = 3.999843853973347;
        const Q: f64 = 0.7071752369554196;

        let k = (PI * F0 / rate).tan();
        let vh = 10f64.powf(GAIN_DB / 20.0);
        let vb = vh.powf(0.4996667741545416);
        let denom = 1.0 + k / Q + k * k;
        Self::new(
            (vh + vb * k / Q + k * k) / denom,
            2.0 * (k * k - vh) / denom,
            (vh - vb * k / Q + k * k) / denom,
            2.0 * (k * k - 1.0) / denom,
            (1.0 - k / Q + k * k) / denom,
        )
    }

    /// The high-pass that removes content below the range hearing weights.
    fn k_highpass(rate: f64) -> Self {
        const F0: f64 = 38.13547087602444;
        const Q: f64 = 0.5003270373238773;

        let k = (PI * F0 / rate).tan();
        let denom = 1.0 + k / Q + k * k;
        Self::new(
            1.0,
            -2.0,
            1.0,
            2.0 * (k * k - 1.0) / denom,
            (1.0 - k / Q + k * k) / denom,
        )
    }

    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.s1;
        self.s1 = self.b1 * x - self.a1 * y + self.s2;
        self.s2 = self.b2 * x - self.a2 * y;
        y
    }
}

/// Accumulates loudness statistics from a stream of analysis-rate mono samples.
pub struct DynamicsCollector {
    shelf: Biquad,
    highpass: Biquad,
    /// Samples per sub-block: the hop, which both block lengths are multiples of.
    sub_block_len: usize,
    /// Sum of weighted squares in the sub-block being filled.
    sub_sum: f64,
    /// Samples in the sub-block being filled.
    sub_count: usize,
    /// Mean weighted square of every completed sub-block.
    sub_blocks: Vec<f64>,
    /// Largest absolute sample seen, unweighted.
    peak: f64,
    /// Sum of unweighted squares, for the crest factor.
    energy: f64,
    /// Samples seen.
    samples: u64,
}

impl DynamicsCollector {
    pub fn new(rate: u32) -> Self {
        let rate = rate.max(1) as f64;
        Self {
            shelf: Biquad::k_shelf(rate),
            highpass: Biquad::k_highpass(rate),
            sub_block_len: ((BLOCK_HOP_SECS * rate).round() as usize).max(1),
            sub_sum: 0.0,
            sub_count: 0,
            sub_blocks: Vec::new(),
            peak: 0.0,
            energy: 0.0,
            samples: 0,
        }
    }

    /// Feed analysis-rate mono samples.
    pub fn push(&mut self, samples: &[f32]) {
        for &sample in samples {
            let x = sample as f64;
            self.peak = self.peak.max(x.abs());
            self.energy += x * x;
            self.samples += 1;

            let weighted = self.highpass.process(self.shelf.process(x));
            self.sub_sum += weighted * weighted;
            self.sub_count += 1;
            if self.sub_count == self.sub_block_len {
                self.sub_blocks.push(self.sub_sum / self.sub_count as f64);
                self.sub_sum = 0.0;
                self.sub_count = 0;
            }
        }
    }

    /// Finish the stream and compute the features.
    ///
    /// A trailing partial sub-block is discarded rather than measured short: a
    /// block is defined by its duration, and a 30 ms remnant scaled up to look
    /// like 100 ms would be a fabricated measurement.
    pub fn finish(self) -> Dynamics {
        Dynamics {
            lufs: self.integrated(),
            crest_factor: self.crest(),
            dynamic_range: self.range(),
        }
    }

    /// Gated integrated loudness, LUFS.
    fn integrated(&self) -> f32 {
        let blocks = self.block_powers(BLOCK_SECS);
        let Some(above_absolute) = gate(&blocks, ABSOLUTE_GATE) else {
            return LUFS_FLOOR;
        };
        // The relative gate is set from the mean of what survived the absolute
        // one, then applied to the same set — two passes, as the standard
        // specifies, not one pass against a threshold derived from everything.
        let threshold = loudness(mean(&above_absolute)) + RELATIVE_GATE;
        match gate(&blocks, threshold.max(ABSOLUTE_GATE)) {
            Some(gated) => loudness(mean(&gated)) as f32,
            None => LUFS_FLOOR,
        }
    }

    /// Peak-to-RMS ratio in decibels, over the whole track.
    ///
    /// Zero when the track carries no energy: a silent track has no peak above
    /// its RMS, and the ratio of two zeroes is not a dynamic measurement.
    fn crest(&self) -> f32 {
        if self.samples == 0 || self.energy <= 0.0 || self.peak <= 0.0 {
            return 0.0;
        }
        let rms = (self.energy / self.samples as f64).sqrt();
        (20.0 * (self.peak / rms).log10()) as f32
    }

    /// Loudness range, in LU.
    ///
    /// Zero when the track is too short to hold two three-second blocks, which
    /// is a statement about the measurement being unavailable rather than
    /// about the track being uniform — a distinction the caller can make,
    /// because it knows the duration.
    fn range(&self) -> f32 {
        let blocks = self.block_powers(RANGE_BLOCK_SECS);
        let Some(above_absolute) = gate(&blocks, ABSOLUTE_GATE) else {
            return 0.0;
        };
        let threshold = loudness(mean(&above_absolute)) + RANGE_GATE;
        let Some(gated) = gate(&blocks, threshold.max(ABSOLUTE_GATE)) else {
            return 0.0;
        };

        let mut levels: Vec<f64> = gated.iter().map(|&p| loudness(p)).collect();
        levels.sort_by(f64::total_cmp);
        (percentile(&levels, RANGE_HIGH_PERCENTILE) - percentile(&levels, RANGE_LOW_PERCENTILE))
            as f32
    }

    /// Mean weighted power of every overlapping block of the given length.
    fn block_powers(&self, block_secs: f64) -> Vec<f64> {
        let per_block = (block_secs / BLOCK_HOP_SECS).round() as usize;
        let hop = if block_secs == RANGE_BLOCK_SECS {
            (RANGE_HOP_SECS / BLOCK_HOP_SECS).round() as usize
        } else {
            1
        };
        if per_block == 0 || self.sub_blocks.len() < per_block {
            return Vec::new();
        }
        (0..=self.sub_blocks.len() - per_block)
            .step_by(hop.max(1))
            .map(|start| mean(&self.sub_blocks[start..start + per_block]))
            .collect()
    }
}

/// Block loudness in LUFS from a mean weighted power.
fn loudness(power: f64) -> f64 {
    if power <= 0.0 {
        return f64::NEG_INFINITY;
    }
    LOUDNESS_OFFSET + 10.0 * power.log10()
}

/// The blocks louder than `threshold` LUFS, or `None` when none are.
fn gate(blocks: &[f64], threshold: f64) -> Option<Vec<f64>> {
    let kept: Vec<f64> = blocks
        .iter()
        .copied()
        .filter(|&p| loudness(p) > threshold)
        .collect();
    if kept.is_empty() { None } else { Some(kept) }
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

/// Linearly interpolated percentile of a sorted slice.
fn percentile(sorted: &[f64], percent: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let position = percent / 100.0 * (sorted.len() - 1) as f64;
    let lower = position.floor() as usize;
    let upper = (lower + 1).min(sorted.len() - 1);
    let fraction = position - lower as f64;
    sorted[lower] * (1.0 - fraction) + sorted[upper] * fraction
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::frames::ANALYSIS_SAMPLE_RATE;

    fn measure(samples: &[f32]) -> Dynamics {
        let mut c = DynamicsCollector::new(ANALYSIS_SAMPLE_RATE);
        // Pushed in irregular blocks, as a decoder would deliver them.
        for block in samples.chunks(1013) {
            c.push(block);
        }
        c.finish()
    }

    /// A sine at `hz` with the given peak amplitude.
    fn tone(hz: f64, amplitude: f64, secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        (0..n)
            .map(|i| (amplitude * (2.0 * PI * hz * i as f64 / rate).sin()) as f32)
            .collect()
    }

    #[test]
    fn a_one_kilohertz_tone_reads_its_own_level() {
        // The calibration every loudness meter is checked against: a 1 kHz
        // sine at -20 dBFS RMS reads -20 LUFS, because K-weighting is flat to
        // within a fraction of a decibel there.
        let amplitude = 0.1 * 2f64.sqrt();
        let d = measure(&tone(1000.0, amplitude, 10.0));
        assert!(
            (d.lufs + 20.0).abs() < 0.5,
            "a -20 dBFS 1 kHz tone read {} LUFS",
            d.lufs
        );
    }

    #[test]
    fn doubling_the_amplitude_adds_six_lu() {
        let quiet = measure(&tone(1000.0, 0.1, 10.0)).lufs;
        let loud = measure(&tone(1000.0, 0.2, 10.0)).lufs;
        assert!(
            (loud - quiet - 6.02).abs() < 0.1,
            "doubling amplitude moved loudness by {} LU",
            loud - quiet
        );
    }

    #[test]
    fn the_weighting_lifts_treble_over_bass() {
        // K-weighting exists to make a high tone read louder than a low one of
        // the same amplitude. If the filter were bypassed the two would be
        // equal, which is the failure this test is here to catch.
        let low = measure(&tone(60.0, 0.2, 10.0)).lufs;
        let high = measure(&tone(4000.0, 0.2, 10.0)).lufs;
        assert!(
            high - low > 6.0,
            "4 kHz read {high} LUFS against 60 Hz at {low} LUFS"
        );
    }

    #[test]
    fn silence_reports_the_measurement_floor() {
        let d = measure(&vec![0.0f32; ANALYSIS_SAMPLE_RATE as usize * 5]);
        assert_eq!(d.lufs, LUFS_FLOOR);
        assert_eq!(d.crest_factor, 0.0);
        assert_eq!(d.dynamic_range, 0.0);
    }

    #[test]
    fn a_sine_has_the_crest_factor_of_a_sine() {
        // Peak over RMS for a sine is sqrt(2), which is 3.01 dB, whatever its
        // amplitude.
        for amplitude in [0.1, 0.5, 1.0] {
            let d = measure(&tone(1000.0, amplitude, 4.0));
            assert!(
                (d.crest_factor - 3.01).abs() < 0.05,
                "a sine at {amplitude} has crest factor {}",
                d.crest_factor
            );
        }
    }

    #[test]
    fn a_square_wave_has_almost_no_crest() {
        let rate = ANALYSIS_SAMPLE_RATE as usize;
        let square: Vec<f32> = (0..rate * 4)
            .map(|i| if (i / 20) % 2 == 0 { 0.5 } else { -0.5 })
            .collect();
        let d = measure(&square);
        assert!(
            d.crest_factor < 0.1,
            "a square wave has crest factor {}",
            d.crest_factor
        );
    }

    #[test]
    fn a_track_that_changes_level_has_a_wider_range_than_one_that_does_not() {
        let steady = measure(&tone(1000.0, 0.3, 40.0)).dynamic_range;

        // Alternating 6-second stretches 20 dB apart.
        let mut varied = Vec::new();
        for i in 0..6 {
            let amplitude = if i % 2 == 0 { 0.3 } else { 0.03 };
            varied.extend(tone(1000.0, amplitude, 6.0));
        }
        let varied = measure(&varied).dynamic_range;

        assert!(steady < 1.0, "a constant tone has a range of {steady} LU");
        assert!(
            varied > 15.0,
            "a track alternating 20 dB has a range of {varied} LU"
        );
    }

    #[test]
    fn a_track_too_short_to_measure_has_no_range() {
        // Under three seconds there is no loudness-range block at all.
        let d = measure(&tone(1000.0, 0.3, 2.0));
        assert_eq!(d.dynamic_range, 0.0);
        assert!(d.lufs > -30.0, "the integrated loudness still measures");
    }

    #[test]
    fn quiet_passages_do_not_drag_the_integrated_loudness_down() {
        // The relative gate's whole purpose: a loud track with a long quiet
        // introduction is as loud as the loud part, not an average of the two.
        let mut samples = tone(1000.0, 0.005, 20.0);
        samples.extend(tone(1000.0, 0.3, 20.0));

        let gated = measure(&samples).lufs;
        let loud_only = measure(&tone(1000.0, 0.3, 20.0)).lufs;
        assert!(
            (gated - loud_only).abs() < 1.0,
            "gated {gated} LUFS against {loud_only} LUFS for the loud part alone"
        );
    }

    #[test]
    fn percentiles_interpolate_between_samples() {
        let sorted = [0.0, 1.0, 2.0, 3.0, 4.0];
        assert_eq!(percentile(&sorted, 0.0), 0.0);
        assert_eq!(percentile(&sorted, 100.0), 4.0);
        assert_eq!(percentile(&sorted, 50.0), 2.0);
        assert!((percentile(&sorted, 10.0) - 0.4).abs() < 1e-12);
        assert_eq!(percentile(&[], 50.0), 0.0);
        assert_eq!(percentile(&[7.0], 90.0), 7.0);
    }

    #[test]
    fn block_length_does_not_depend_on_how_samples_arrived() {
        let samples = tone(1000.0, 0.25, 12.0);
        let mut one_push = DynamicsCollector::new(ANALYSIS_SAMPLE_RATE);
        one_push.push(&samples);
        assert_eq!(one_push.finish(), measure(&samples));
    }
}

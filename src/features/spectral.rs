//! Spectral descriptors, summarized over the track.
//!
//! The per-frame values are computed by the shared front-end; this module only
//! reduces them to one number each. The reduction is the energy-weighted mean
//! rather than the plain mean, so a track's descriptors describe the audio a
//! listener hears rather than being pulled toward the shape of the noise floor
//! by every silent frame in a fade-out.
//!
//! No summary is withheld: a frame series always has these values, and the
//! degenerate case — a track with no energy at all — reports zeroes, which is
//! what the weighted mean of nothing is defined as here rather than a stand-in
//! for a measurement that was skipped.
//!
//! One descriptor here is not a mean but a measure of movement. `timbre_jitter`
//! reports how much the centroid changes from one frame to the next, which is
//! the thing every other summary in this module deliberately averages away.

use crate::features::frames::FrameSeries;

/// Frames quieter than this, relative to the track's 95th-percentile frame, are
/// left out of [`Spectral::timbre_jitter`].
///
/// The centroid of near-silence is the centroid of the noise floor, and it
/// wanders freely. Including a fade-out or a gap between movements would report
/// that wandering as timbral movement in the music.
const SILENCE_FLOOR_DB: f64 = -60.0;

/// Percentile used as the loudness reference when deciding which frames are
/// audible. High rather than maximum, so one clipped transient cannot set the
/// scale for the whole track.
const LOUDNESS_REFERENCE_PERCENTILE: f64 = 0.95;

/// Everything the spectral stage produces, apart from stereo width, which
/// cannot be read from the downmixed spectrogram.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spectral {
    /// Energy-weighted mean spectral centroid, in hertz.
    pub centroid: f32,
    /// Energy-weighted mean spectral rolloff, in hertz.
    pub rolloff: f32,
    /// Energy-weighted mean spectral flatness, in `[0, 1]`.
    pub flatness: f32,
    /// Energy-weighted mean spectral bandwidth, in hertz.
    pub bandwidth: f32,
    /// Energy-weighted mean share of power below 200 Hz, in `[0, 1]`.
    pub low_end_energy: f32,
    /// Mean absolute change in log2 centroid between adjacent audible frames,
    /// in octaves per frame.
    ///
    /// Frames are 23 ms apart, so this is texture rather than development: a
    /// held chord barely moves, a busy mix rustles. It is measured in octaves
    /// so that the same amount of musical movement scores the same whether it
    /// happens around 200 Hz or 2 kHz.
    pub timbre_jitter: f32,
}

/// Summarize the spectral series for one track.
pub fn estimate(series: &FrameSeries) -> Spectral {
    Spectral {
        centroid: series.weighted_mean(&series.centroid) as f32,
        rolloff: series.weighted_mean(&series.rolloff) as f32,
        flatness: series.weighted_mean(&series.flatness) as f32,
        bandwidth: series.weighted_mean(&series.bandwidth) as f32,
        low_end_energy: series.weighted_mean(&series.low_ratio) as f32,
        timbre_jitter: timbre_jitter(series) as f32,
    }
}

/// Mean absolute frame-to-frame change in log2 centroid over audible frames.
///
/// Zero when fewer than two frames are audible: a track with one audible frame
/// has no change to measure, and zero is the sum of no changes rather than a
/// claim that the track is perfectly steady. That case is silence or near it,
/// where the distinction does not arise.
///
/// Note that the silent frames are dropped rather than bridged, so the step
/// across a gap is measured between the frames either side of it. That treats a
/// pause as continuity rather than as a jump, which is the reading that matches
/// how the music sounds.
fn timbre_jitter(series: &FrameSeries) -> f64 {
    let audible = audible_frames(series);
    if audible.len() < 2 {
        return 0.0;
    }
    let octaves: Vec<f64> = audible
        .iter()
        .map(|&i| (series.centroid[i].max(1.0) as f64).log2())
        .collect();
    octaves.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (octaves.len() - 1) as f64
}

/// Indices of the frames loud enough for their spectral shape to be the music's
/// rather than the noise floor's.
fn audible_frames(series: &FrameSeries) -> Vec<usize> {
    if series.frames == 0 {
        return Vec::new();
    }
    let mut sorted = series.energy.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let index =
        ((sorted.len() as f64 * LOUDNESS_REFERENCE_PERCENTILE) as usize).min(sorted.len() - 1);
    let reference = sorted[index].max(f32::MIN_POSITIVE) as f64;
    let floor = reference * 10f64.powf(SILENCE_FLOOR_DB / 10.0);
    (0..series.frames)
        .filter(|&i| (series.energy[i] as f64) > floor)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::frames::{ANALYSIS_SAMPLE_RATE, FrameCollector};

    fn analyse(samples: &[f32]) -> Spectral {
        let mut c = FrameCollector::new();
        c.push(samples);
        estimate(&c.finish())
    }

    fn tone(hz: f64, secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * hz * i as f64 / rate).sin() as f32)
            .collect()
    }

    fn noise(secs: f64) -> Vec<f32> {
        let mut rng: u32 = 0xfeed_face;
        (0..(ANALYSIS_SAMPLE_RATE as f64 * secs) as usize)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
            })
            .collect()
    }

    #[test]
    fn a_bass_tone_lands_in_the_low_end() {
        let low = analyse(&tone(80.0, 3.0));
        let high = analyse(&tone(5000.0, 3.0));
        assert!(
            low.low_end_energy > 0.9,
            "an 80 Hz tone put only {} of its energy below 200 Hz",
            low.low_end_energy
        );
        assert!(
            high.low_end_energy < 0.05,
            "a 5 kHz tone put {} of its energy below 200 Hz",
            high.low_end_energy
        );
    }

    #[test]
    fn a_tone_is_narrow_and_noise_is_wide() {
        let tonal = analyse(&tone(1000.0, 3.0));
        let noisy = analyse(&noise(3.0));
        assert!(
            tonal.bandwidth < noisy.bandwidth,
            "tone bandwidth {} is not below noise {}",
            tonal.bandwidth,
            noisy.bandwidth
        );
        assert!(
            tonal.flatness < 0.05 && noisy.flatness > 0.2,
            "flatness: tone {}, noise {}",
            tonal.flatness,
            noisy.flatness
        );
    }

    #[test]
    fn rolloff_follows_the_content() {
        let low = analyse(&tone(300.0, 3.0));
        let high = analyse(&tone(6000.0, 3.0));
        assert!(low.rolloff < high.rolloff);
        assert!(
            (low.centroid - 300.0).abs() < 80.0,
            "a 300 Hz tone has centroid {}",
            low.centroid
        );
    }

    #[test]
    fn silence_summarizes_to_zeroes_rather_than_to_noise() {
        let s = analyse(&vec![0.0f32; ANALYSIS_SAMPLE_RATE as usize * 2]);
        assert_eq!(
            s,
            Spectral {
                centroid: 0.0,
                rolloff: 0.0,
                flatness: 0.0,
                bandwidth: 0.0,
                low_end_energy: 0.0,
                timbre_jitter: 0.0,
            }
        );
    }

    #[test]
    fn a_steady_tone_jitters_less_than_a_changing_one() {
        let steady = analyse(&tone(440.0, 6.0)).timbre_jitter;

        // The same total duration, but alternating between two octaves every
        // quarter second: the same energy-weighted mean centroid region, a very
        // different amount of movement.
        let mut alternating = Vec::new();
        for i in 0..24 {
            alternating.extend(tone(if i % 2 == 0 { 220.0 } else { 3520.0 }, 0.25));
        }
        let moving = analyse(&alternating).timbre_jitter;

        assert!(
            moving > steady * 5.0,
            "a tone alternating across four octaves jittered {moving}, \
             a steady one {steady}"
        );
    }

    #[test]
    fn a_silent_tail_is_not_counted_as_timbral_movement() {
        // Six seconds of tone, then six of digital silence. The centroid of
        // silence is the centroid of nothing and wanders freely; if those
        // frames were included, half this track would read as movement.
        let mut with_tail = tone(440.0, 6.0);
        with_tail.extend(std::iter::repeat_n(
            0.0f32,
            ANALYSIS_SAMPLE_RATE as usize * 6,
        ));
        let tailed = analyse(&with_tail).timbre_jitter;

        // Measured against real movement rather than against the untailed tone:
        // a steady tone's jitter is so near zero that the two transition frames
        // at the fade are a large relative change and a negligible absolute
        // one. What matters is that the track still reads as steady.
        let mut alternating = Vec::new();
        for i in 0..24 {
            alternating.extend(tone(if i % 2 == 0 { 220.0 } else { 3520.0 }, 0.25));
        }
        let moving = analyse(&alternating).timbre_jitter;

        assert!(
            tailed < moving / 20.0,
            "a tone with a silent tail jittered {tailed} against genuinely \
             moving material's {moving}"
        );
    }

    #[test]
    fn a_loud_passage_outweighs_a_quiet_one() {
        // Twenty seconds of bass at full level followed by two seconds of
        // treble at a twentieth of it. A plain mean over frames would pull the
        // centroid up by the quiet tail; the weighted mean should barely move.
        let mut samples = tone(100.0, 20.0);
        samples.extend(tone(8000.0, 2.0).iter().map(|s| s * 0.05));

        let mixed = analyse(&samples).centroid;
        let bass_only = analyse(&tone(100.0, 20.0)).centroid;
        assert!(
            (mixed - bass_only).abs() < 100.0,
            "a quiet treble tail moved the centroid from {bass_only} to {mixed}"
        );
    }
}

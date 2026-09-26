//! Stereo width, measured from the interleaved samples before downmixing.
//!
//! Width is the side channel's share of the mid/side pair:
//!
//! ```text
//! mid  = (L + R) / 2      side = (L - R) / 2
//! width = rms(side) / (rms(mid) + rms(side))
//! ```
//!
//! which is 0 for a mono file or a dual-mono one, 0.5 for two uncorrelated
//! channels of equal level, and 1 for a fully out-of-phase pair.
//!
//! # Why a ratio rather than an inter-channel correlation
//!
//! Correlation is the usual measure and is awkward here for two reasons. It is
//! undefined when either channel is silent — which a fade-in or a hard-panned
//! passage produces routinely — and its sign carries information that would
//! have to be discarded to keep the feature in `[0, 1]`, at which point a
//! centred mono signal and an anti-phase one become indistinguishable. The
//! energy ratio is defined whenever there is any audio at all and orders the
//! two extremes the way a listener would.
//!
//! This is the one feature that cannot be read from the shared STFT: the
//! spectrogram is computed from the downmix, by which point the channel
//! difference is gone. It is accumulated in parallel during the same decode.

/// Accumulates stereo statistics from a stream of interleaved samples.
#[derive(Debug, Default)]
pub struct StereoCollector {
    /// Sum of squared mid samples.
    mid_energy: f64,
    /// Sum of squared side samples.
    side_energy: f64,
    /// Frames seen.
    frames: u64,
    /// Whether any block carried more than one channel.
    ///
    /// A mono file reports a width of zero, which is a measurement — it has no
    /// stereo image — and the flag is what distinguishes that from a stereo
    /// file whose channels happen to be identical. Both report zero; only the
    /// reason differs, and it is recorded in case a later stage needs it.
    stereo: bool,
}

impl StereoCollector {
    pub fn new() -> Self {
        Self::default()
    }

    /// Feed interleaved samples at any rate.
    ///
    /// Channels beyond the first two are ignored: width is a property of the
    /// stereo image, and the library holds no genuinely multichannel material.
    pub fn push(&mut self, interleaved: &[f32], channels: usize) {
        let channels = channels.max(1);
        if channels == 1 {
            self.frames += interleaved.len() as u64;
            self.mid_energy += interleaved.iter().map(|&s| s as f64 * s as f64).sum::<f64>();
            return;
        }
        self.stereo = true;
        for frame in interleaved.chunks_exact(channels) {
            let left = frame[0] as f64;
            let right = frame[1] as f64;
            let mid = 0.5 * (left + right);
            let side = 0.5 * (left - right);
            self.mid_energy += mid * mid;
            self.side_energy += side * side;
            self.frames += 1;
        }
    }

    /// Whether the stream carried more than one channel.
    #[cfg(test)]
    pub fn is_stereo(&self) -> bool {
        self.stereo
    }

    /// Stereo width in `[0, 1]`.
    ///
    /// Zero for a mono file and for silence: neither has a stereo image, and
    /// zero is the measurement rather than a stand-in for a missing one.
    pub fn width(&self) -> f32 {
        if self.frames == 0 {
            return 0.0;
        }
        let mid = (self.mid_energy / self.frames as f64).sqrt();
        let side = (self.side_energy / self.frames as f64).sqrt();
        if mid + side <= 0.0 {
            return 0.0;
        }
        (side / (mid + side)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Interleave two channels.
    fn interleave(left: &[f32], right: &[f32]) -> Vec<f32> {
        left.iter()
            .zip(right)
            .flat_map(|(&l, &r)| [l, r])
            .collect()
    }

    fn tone(hz: f64, n: usize, phase: f64) -> Vec<f32> {
        (0..n)
            .map(|i| {
                (2.0 * std::f64::consts::PI * hz * i as f64 / 22_050.0 + phase).sin() as f32
            })
            .collect()
    }

    fn noise(seed: u32, n: usize) -> Vec<f32> {
        let mut rng = seed;
        (0..n)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
            })
            .collect()
    }

    fn width_of(interleaved: &[f32], channels: usize) -> f32 {
        let mut c = StereoCollector::new();
        // Pushed in whole frames, in irregular blocks.
        for block in interleaved.chunks(channels * 97) {
            c.push(block, channels);
        }
        c.width()
    }

    #[test]
    fn a_mono_stream_has_no_width() {
        let mono = tone(440.0, 4410, 0.0);
        assert_eq!(width_of(&mono, 1), 0.0);
        let mut c = StereoCollector::new();
        c.push(&mono, 1);
        assert!(!c.is_stereo(), "a one-channel push is not stereo");
    }

    #[test]
    fn identical_channels_have_no_width() {
        let signal = tone(440.0, 4410, 0.0);
        let width = width_of(&interleave(&signal, &signal), 2);
        assert!(width < 1e-6, "dual mono measured {width}");
    }

    #[test]
    fn dual_mono_is_still_reported_as_stereo() {
        let signal = tone(440.0, 441, 0.0);
        let mut c = StereoCollector::new();
        c.push(&interleave(&signal, &signal), 2);
        assert!(c.is_stereo());
        assert!(c.width() < 1e-6);
    }

    #[test]
    fn anti_phase_channels_are_fully_wide() {
        let signal = tone(440.0, 4410, 0.0);
        let inverted: Vec<f32> = signal.iter().map(|s| -s).collect();
        let width = width_of(&interleave(&signal, &inverted), 2);
        assert!((width - 1.0).abs() < 1e-6, "anti-phase measured {width}");
    }

    #[test]
    fn uncorrelated_channels_sit_in_the_middle() {
        let width = width_of(&interleave(&noise(1, 44_100), &noise(9_999, 44_100)), 2);
        assert!(
            (width - 0.5).abs() < 0.02,
            "uncorrelated noise measured {width}"
        );
    }

    #[test]
    fn width_grows_with_channel_difference() {
        let left = tone(440.0, 44_100, 0.0);
        let same = width_of(&interleave(&left, &left), 2);
        let slightly = width_of(&interleave(&left, &tone(440.0, 44_100, 0.2)), 2);
        let very = width_of(&interleave(&left, &tone(440.0, 44_100, 1.5)), 2);
        assert!(
            same < slightly && slightly < very,
            "width did not grow: {same}, {slightly}, {very}"
        );
    }

    #[test]
    fn silence_and_an_empty_stream_have_no_width() {
        assert_eq!(width_of(&vec![0.0f32; 2048], 2), 0.0);
        assert_eq!(StereoCollector::new().width(), 0.0);
    }

    #[test]
    fn channels_beyond_the_first_two_are_ignored() {
        // A hard-panned front pair with unrelated material in the surrounds
        // measures the same as the pair alone.
        let left = tone(440.0, 1024, 0.0);
        let right = tone(660.0, 1024, 0.0);
        let rear = noise(7, 1024);

        let pair = interleave(&left, &right);
        let quad: Vec<f32> = (0..1024)
            .flat_map(|i| [left[i], right[i], rear[i], rear[i]])
            .collect();

        let from_pair = width_of(&pair, 2);
        let from_quad = width_of(&quad, 4);
        assert!(
            (from_pair - from_quad).abs() < 1e-6,
            "{from_pair} against {from_quad}"
        );
    }
}

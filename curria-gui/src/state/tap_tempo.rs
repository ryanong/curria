//! Working out a tempo from taps along to a song.

use std::time::{Duration, Instant};

/// Fewer taps than this say too little.
const TAPS_NEEDED: u32 = 4;
/// After a longer pause the count starts again.
const LONGEST_PAUSE: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub struct TapTempo {
    run: Option<Run>,
}

/// Taps without a long pause between them.
#[derive(Debug, Clone, Copy)]
struct Run {
    first: Instant,
    last: Instant,
    taps: u32,
}

impl TapTempo {
    /// Count a tap, returning the BPM of the taps so far once there are enough.
    pub fn tap(&mut self, at: Instant) -> Option<u32> {
        let run = match self.run {
            Some(run) if at.duration_since(run.last) <= LONGEST_PAUSE => Run {
                last: at,
                taps: run.taps + 1,
                ..run
            },
            _ => Run {
                first: at,
                last: at,
                taps: 1,
            },
        };
        self.run = Some(run);
        run.bpm()
    }
}

impl Run {
    /// From the first tap to the last, which evens out uneven ones.
    fn bpm(&self) -> Option<u32> {
        let secs = self.last.duration_since(self.first).as_secs_f64();
        if self.taps < TAPS_NEEDED || secs == 0.0 {
            return None;
        }
        Some((f64::from(self.taps - 1) * 60.0 / secs).round() as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the last of the taps at these milliseconds gives.
    fn last_of(taps_at: &[u64]) -> Option<u32> {
        let start = Instant::now();
        let mut tempo = TapTempo::default();
        taps_at
            .iter()
            .map(|&at| tempo.tap(start + Duration::from_millis(at)))
            .last()
            .flatten()
    }

    #[test]
    fn eight_taps_half_a_second_apart_give_120() {
        let taps = [0, 500, 1000, 1500, 2000, 2500, 3000, 3500];

        assert_eq!(last_of(&taps), Some(120));
    }

    #[test]
    fn three_taps_give_nothing() {
        assert_eq!(last_of(&[0, 500, 1000]), None);
    }

    #[test]
    fn uneven_taps_are_evened_out_over_the_run() {
        assert_eq!(last_of(&[0, 460, 1040, 1500]), Some(120));
    }

    #[test]
    fn a_4_second_pause_starts_again() {
        let six_taps_and_a_late_one = [0, 500, 1000, 1500, 2000, 2500, 6500];
        let four_after_the_pause = [0, 500, 1000, 1500, 5500, 6500, 7500, 8500];

        assert_eq!(last_of(&six_taps_and_a_late_one), None);
        assert_eq!(last_of(&four_after_the_pause), Some(60));
    }
}

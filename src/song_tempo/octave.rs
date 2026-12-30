//! Half or double time: the one choice the tempo estimator leaves open that
//! matters most. Its candidates hold both readings of a slow song, and the
//! stronger is often the double.

use crate::features::TempoCandidate;
use crate::features::tempo::{MAX_BPM, MIN_BPM};

/// The strongest candidate and a candidate at half or double its tempo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OctavePair {
    pub slow: f64,
    pub fast: f64,
}

/// Which reading of a pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reading {
    Slow,
    Fast,
}

/// At or above this, the slow reading is the song's tempo.
const SLOW_AT_LEAST: f64 = 75.0;
/// Below this, the slow reading is half the song's tempo.
const SLOW_BELOW_IS_HALF: f64 = 60.0;
/// Between the two, a slow beat that holds this many onsets or more is
/// really two beats.
const ONSETS_PER_BEAT_FOR_FAST: f64 = 3.5;

/// A candidate counts as the double of `bpm` within this many BPM below and
/// above, the same window the measurements on file BPMs used.
const DOUBLE_BELOW: f64 = 1.0;
const DOUBLE_ABOVE: f64 = 2.0;

impl OctavePair {
    /// The strongest candidate's own half or double, if one is among the
    /// candidates. Never a pair between two weaker candidates, which would
    /// swap in a tempo the estimator did not favour.
    pub fn of(candidates: &[TempoCandidate]) -> Option<Self> {
        let (primary, rest) = candidates.split_first()?;
        let primary = primary.bpm as f64;
        rest.iter().map(|c| c.bpm as f64).find_map(|other| {
            if is_double(other, primary) {
                Some(Self {
                    slow: primary,
                    fast: other,
                })
            } else if is_double(primary, other) {
                Some(Self {
                    slow: other,
                    fast: primary,
                })
            } else {
                None
            }
        })
    }

    /// The pair's reading for a song with this many onsets a second.
    pub fn read_by_range(&self, onset_rate: f64) -> Reading {
        if self.slow >= SLOW_AT_LEAST {
            return Reading::Slow;
        }
        if self.slow < SLOW_BELOW_IS_HALF {
            return Reading::Fast;
        }
        if self.onsets_per_slow_beat(onset_rate) < ONSETS_PER_BEAT_FOR_FAST {
            Reading::Slow
        } else {
            Reading::Fast
        }
    }

    /// The reading nearer, in octaves, to the given tempo.
    pub fn nearer_to(&self, bpm: f64) -> Reading {
        if octaves_apart(self.slow, bpm) < octaves_apart(self.fast, bpm) {
            Reading::Slow
        } else {
            Reading::Fast
        }
    }

    pub fn bpm(&self, reading: Reading) -> f64 {
        match reading {
            Reading::Slow => self.slow,
            Reading::Fast => self.fast,
        }
    }

    fn onsets_per_slow_beat(&self, onset_rate: f64) -> f64 {
        onset_rate * 60.0 / self.slow
    }
}

/// The beat heard at `bpm`, its half or its double, whichever is nearest in
/// octaves to the `suggested` tempo. Only tempos analysis considers count.
pub fn nearest_octave_to(suggested: f64, bpm: f64) -> f64 {
    [bpm / 2.0, bpm * 2.0]
        .into_iter()
        .filter(|other| (MIN_BPM..=MAX_BPM).contains(other))
        .fold(bpm, |nearest, other| {
            if octaves_apart(other, suggested) < octaves_apart(nearest, suggested) {
                other
            } else {
                nearest
            }
        })
}

fn octaves_apart(a: f64, b: f64) -> f64 {
    (a / b).log2().abs()
}

fn is_double(fast: f64, slow: f64) -> bool {
    let gap = fast - 2.0 * slow;
    (-DOUBLE_BELOW..=DOUBLE_ABOVE).contains(&gap)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidates(bpms: &[f32]) -> Vec<TempoCandidate> {
        bpms.iter()
            .map(|&bpm| TempoCandidate {
                bpm,
                strength: 1.0,
                octave_of_primary: None,
            })
            .collect()
    }

    fn pair(slow: f64) -> OctavePair {
        OctavePair {
            slow,
            fast: 2.0 * slow,
        }
    }

    #[test]
    fn pairs_the_strongest_with_its_half() {
        let pair = OctavePair::of(&candidates(&[168.0, 84.0, 112.0]));

        assert_eq!(
            pair,
            Some(OctavePair {
                slow: 84.0,
                fast: 168.0
            })
        );
    }

    #[test]
    fn pairs_the_strongest_with_its_double() {
        let pair = OctavePair::of(&candidates(&[80.0, 160.0]));

        assert_eq!(
            pair,
            Some(OctavePair {
                slow: 80.0,
                fast: 160.0
            })
        );
    }

    #[test]
    fn never_pairs_two_weaker_candidates() {
        // 88 and 176 are an octave apart, but neither is the strongest.
        let pair = OctavePair::of(&candidates(&[117.0, 88.0, 176.0]));

        assert_eq!(pair, None);
    }

    #[test]
    fn a_three_to_four_candidate_is_not_a_pair() {
        let pair = OctavePair::of(&candidates(&[124.0, 93.0]));

        assert_eq!(pair, None);
    }

    #[test]
    fn slow_reading_at_75_is_the_tempo() {
        assert_eq!(pair(75.0).read_by_range(20.0), Reading::Slow);
    }

    #[test]
    fn slow_reading_at_59_is_half_the_tempo() {
        assert_eq!(pair(59.0).read_by_range(0.0), Reading::Fast);
    }

    #[test]
    fn between_60_and_75_few_onsets_per_beat_read_slow() {
        // 3.4 onsets on each 70 BPM beat.
        let onset_rate = 3.4 * 70.0 / 60.0;

        assert_eq!(pair(70.0).read_by_range(onset_rate), Reading::Slow);
    }

    #[test]
    fn between_60_and_75_many_onsets_per_beat_read_fast() {
        // 3.6 onsets on each 70 BPM beat.
        let onset_rate = 3.6 * 70.0 / 60.0;

        assert_eq!(pair(70.0).read_by_range(onset_rate), Reading::Fast);
    }

    #[test]
    fn a_calm_suggestion_halves_a_beat_heard_fast() {
        assert_eq!(nearest_octave_to(65.0, 126.0), 63.0);
    }

    #[test]
    fn a_fast_suggestion_keeps_a_fast_beat_and_doubles_a_slow_one() {
        assert_eq!(nearest_octave_to(120.0, 122.0), 122.0);
        assert_eq!(nearest_octave_to(120.0, 61.0), 122.0);
    }

    #[test]
    fn a_half_or_double_outside_the_tempos_considered_is_never_chosen() {
        assert_eq!(nearest_octave_to(40.0, 78.0), 78.0);
        assert_eq!(nearest_octave_to(220.0, 112.0), 112.0);
    }

    #[test]
    fn nearer_to_picks_by_octave_distance() {
        assert_eq!(pair(84.0).nearer_to(90.0), Reading::Slow);
        assert_eq!(pair(84.0).nearer_to(140.0), Reading::Fast);
    }
}

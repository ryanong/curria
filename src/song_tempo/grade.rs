//! A song's measured tempo and how far it can be trusted.

use crate::features::{AudioFeatures, TempoCandidate};
use crate::song_tempo::octave::OctavePair;

/// What analysis measured about a song's beat.
#[derive(Debug, Clone, Copy)]
pub struct BeatMeasurements<'a> {
    pub candidates: &'a [TempoCandidate],
    pub beat_confidence: f32,
    pub onset_rate: f32,
}

impl<'a> From<&'a AudioFeatures> for BeatMeasurements<'a> {
    fn from(features: &'a AudioFeatures) -> Self {
        Self {
            candidates: &features.tempo_candidates,
            beat_confidence: features.beat_confidence,
            onset_rate: features.onset_rate,
        }
    }
}

/// Below this beat confidence a tempo is never sure. Both songs the user
/// tapped and found wrong sat under it; every song above it was right.
const SURE_BEAT_CONFIDENCE: f32 = 0.40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    /// Can be offered to the home.
    Sure,
    /// Shown, marked as measured, never written.
    Estimate,
    /// Not shown: no beat, or the two ways of choosing disagree.
    None,
}

impl Grade {
    pub fn as_str(self) -> &'static str {
        match self {
            Grade::Sure => "sure",
            Grade::Estimate => "estimate",
            Grade::None => "none",
        }
    }

    pub fn parse(value: &str) -> anyhow::Result<Self> {
        match value {
            "sure" => Ok(Grade::Sure),
            "estimate" => Ok(Grade::Estimate),
            "none" => Ok(Grade::None),
            other => anyhow::bail!("Unknown tempo grade {other:?}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasuredTempo {
    /// `None` exactly when the grade is [`Grade::None`].
    pub bpm: Option<f64>,
    pub grade: Grade,
}

impl MeasuredTempo {
    const NONE: Self = Self {
        bpm: None,
        grade: Grade::None,
    };

    /// Choose and grade a song's tempo from its own measurements and the
    /// tempo its nearest neighbours vote for, if any could vote.
    pub fn choose(beat: BeatMeasurements, neighbour_tempo: Option<f64>) -> Self {
        let Some(primary) = beat.candidates.first() else {
            return Self::NONE;
        };
        let steady = beat.beat_confidence >= SURE_BEAT_CONFIDENCE;
        let Some(pair) = OctavePair::of(beat.candidates) else {
            return Self::graded(primary.bpm as f64, steady);
        };

        let by_range = pair.read_by_range(beat.onset_rate as f64);
        let Some(neighbour_tempo) = neighbour_tempo else {
            return Self::graded(pair.bpm(by_range), false);
        };
        if pair.nearer_to(neighbour_tempo) == by_range {
            Self::graded(pair.bpm(by_range), steady)
        } else {
            Self::NONE
        }
    }

    fn graded(bpm: f64, sure: bool) -> Self {
        let grade = if sure { Grade::Sure } else { Grade::Estimate };
        Self {
            bpm: Some(bpm),
            grade,
        }
    }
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

    fn beat(
        candidates: &[TempoCandidate],
        beat_confidence: f32,
        onset_rate: f32,
    ) -> BeatMeasurements<'_> {
        BeatMeasurements {
            candidates,
            beat_confidence,
            onset_rate,
        }
    }

    #[test]
    fn both_agree_on_a_steady_beat_is_sure() {
        let bpms = candidates(&[160.0, 80.0]);
        let song = beat(&bpms, 0.45, 3.0);

        let tempo = MeasuredTempo::choose(song, Some(82.0));

        assert_eq!(
            tempo,
            MeasuredTempo {
                bpm: Some(80.0),
                grade: Grade::Sure
            }
        );
    }

    #[test]
    fn a_weak_beat_is_an_estimate() {
        let bpms = candidates(&[152.0, 76.0]);
        let song = beat(&bpms, 0.38, 3.0);

        let tempo = MeasuredTempo::choose(song, Some(80.0));

        assert_eq!(
            tempo,
            MeasuredTempo {
                bpm: Some(76.0),
                grade: Grade::Estimate
            }
        );
    }

    #[test]
    fn ways_that_disagree_give_none() {
        let bpms = candidates(&[152.0, 76.0]);
        let song = beat(&bpms, 0.5, 3.0);

        let tempo = MeasuredTempo::choose(song, Some(150.0));

        assert_eq!(tempo, MeasuredTempo::NONE);
    }

    #[test]
    fn no_beat_gives_none() {
        let bpms = candidates(&[]);
        let song = beat(&bpms, 0.2, 1.0);

        assert_eq!(
            MeasuredTempo::choose(song, Some(120.0)),
            MeasuredTempo::NONE
        );
    }

    #[test]
    fn no_choice_to_make_on_a_steady_beat_is_sure() {
        let bpms = candidates(&[124.0, 93.0]);
        let song = beat(&bpms, 0.5, 4.0);

        let tempo = MeasuredTempo::choose(song, None);

        assert_eq!(
            tempo,
            MeasuredTempo {
                bpm: Some(124.0),
                grade: Grade::Sure
            }
        );
    }

    #[test]
    fn no_voters_leaves_an_octave_choice_an_estimate() {
        let bpms = candidates(&[168.0, 84.0]);
        let song = beat(&bpms, 0.5, 3.0);

        let tempo = MeasuredTempo::choose(song, None);

        assert_eq!(
            tempo,
            MeasuredTempo {
                bpm: Some(84.0),
                grade: Grade::Estimate
            }
        );
    }
}

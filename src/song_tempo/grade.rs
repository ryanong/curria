//! A song's measured tempo and how far it can be trusted.

use crate::features::audio_features::PULSE_THRESHOLD;
use crate::features::{AudioFeatures, TempoCandidate};
use crate::song_tempo::octave::{OctavePair, nearest_octave_to};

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

impl BeatMeasurements<'_> {
    /// The tempo heard most strongly, when the beat is strong enough to count.
    fn strongest(&self) -> Option<f64> {
        let heard = self.candidates.first()?;
        (self.beat_confidence >= PULSE_THRESHOLD).then_some(heard.bpm as f64)
    }
}

/// Tempos to choose half or double time by, where each is known.
#[derive(Debug, Clone, Copy, Default)]
pub struct SuggestedTempos {
    /// What the songs that sound most like it vote for.
    pub by_neighbours: Option<f64>,
    /// What suits its intensity, measured without a tempo.
    pub by_intensity: Option<f64>,
}

/// Below this beat confidence neither onsets nor neighbours choose well
/// between half and double time, so intensity chooses alone.
const CLEAR_BEAT_CONFIDENCE: f32 = 0.30;

/// Below this beat confidence a tempo is never sure. Both songs the user
/// tapped and found wrong sat under it; every song above it was right.
const SURE_BEAT_CONFIDENCE: f32 = 0.40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    /// Can be offered to the home.
    Sure,
    /// Shown marked as an estimate, and offered to the home apart.
    Estimate,
    /// Not shown: no beat strong enough to count.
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
    /// tempos suggested for it.
    pub fn choose(beat: BeatMeasurements, suggested: SuggestedTempos) -> Self {
        let Some(strongest) = beat.strongest() else {
            return Self::NONE;
        };
        if beat.beat_confidence < CLEAR_BEAT_CONFIDENCE {
            let bpm = suggested
                .by_intensity
                .map_or(strongest, |tempo| nearest_octave_to(tempo, strongest));
            return Self::graded(bpm, false);
        }
        let steady = beat.beat_confidence >= SURE_BEAT_CONFIDENCE;
        let Some(pair) = OctavePair::of(beat.candidates) else {
            return Self::graded(strongest, steady);
        };

        let by_range = pair.read_by_range(beat.onset_rate as f64);
        let by_neighbours = suggested.by_neighbours.map(|tempo| pair.nearer_to(tempo));
        if by_neighbours.is_none_or(|reading| reading == by_range) {
            return Self::graded(pair.bpm(by_range), steady && by_neighbours.is_some());
        }
        let by_intensity = suggested.by_intensity.map(|tempo| pair.nearer_to(tempo));
        Self::graded(pair.bpm(by_intensity.unwrap_or(by_range)), false)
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

    fn neighbours(bpm: f64) -> SuggestedTempos {
        SuggestedTempos {
            by_neighbours: Some(bpm),
            by_intensity: None,
        }
    }

    fn intensity(bpm: f64) -> SuggestedTempos {
        SuggestedTempos {
            by_neighbours: None,
            by_intensity: Some(bpm),
        }
    }

    fn sure(bpm: f64) -> MeasuredTempo {
        MeasuredTempo {
            bpm: Some(bpm),
            grade: Grade::Sure,
        }
    }

    fn estimate(bpm: f64) -> MeasuredTempo {
        MeasuredTempo {
            bpm: Some(bpm),
            grade: Grade::Estimate,
        }
    }

    #[test]
    fn both_agree_on_a_steady_beat_is_sure() {
        let bpms = candidates(&[160.0, 80.0]);

        let tempo = MeasuredTempo::choose(beat(&bpms, 0.40, 3.0), neighbours(82.0));

        assert_eq!(tempo, sure(80.0));
    }

    #[test]
    fn both_agree_on_an_unsteady_beat_is_an_estimate() {
        let bpms = candidates(&[152.0, 76.0]);

        let tempo = MeasuredTempo::choose(beat(&bpms, 0.38, 3.0), neighbours(80.0));

        assert_eq!(tempo, estimate(76.0));
    }

    #[test]
    fn intensity_decides_where_the_two_ways_disagree() {
        let bpms = candidates(&[122.0, 61.0]);
        // Few onsets a beat read slow, against neighbours that are fast.
        let song = beat(&bpms, 0.50, 2.0);
        let suggested = |by_intensity| SuggestedTempos {
            by_neighbours: Some(125.0),
            by_intensity: Some(by_intensity),
        };

        assert_eq!(
            MeasuredTempo::choose(song, suggested(115.0)),
            estimate(122.0)
        );
        assert_eq!(MeasuredTempo::choose(song, suggested(65.0)), estimate(61.0));
    }

    #[test]
    fn a_weak_beat_is_read_with_intensity_alone() {
        // On a clear beat, onsets would read these as 126.
        let bpms = candidates(&[126.0]);

        for confidence in [0.10, 0.29] {
            let tempo = MeasuredTempo::choose(beat(&bpms, confidence, 9.0), intensity(65.0));
            assert_eq!(tempo, estimate(63.0), "at {confidence}");
        }
    }

    #[test]
    fn a_weak_beat_ignores_its_neighbours() {
        let bpms = candidates(&[126.0, 63.0]);
        let suggested = SuggestedTempos {
            by_neighbours: Some(126.0),
            by_intensity: Some(65.0),
        };

        let tempo = MeasuredTempo::choose(beat(&bpms, 0.20, 9.0), suggested);

        assert_eq!(tempo, estimate(63.0));
    }

    #[test]
    fn from_030_a_beat_is_not_halved_by_intensity_alone() {
        let bpms = candidates(&[126.0]);

        let tempo = MeasuredTempo::choose(beat(&bpms, 0.30, 3.0), intensity(65.0));

        assert_eq!(tempo, estimate(126.0));
    }

    #[test]
    fn a_beat_too_weak_to_count_gives_none() {
        let bpms = candidates(&[126.0]);

        let tempo = MeasuredTempo::choose(beat(&bpms, 0.05, 3.0), intensity(65.0));

        assert_eq!(tempo, MeasuredTempo::NONE);
    }

    #[test]
    fn no_candidates_give_none() {
        let tempo = MeasuredTempo::choose(beat(&[], 0.2, 1.0), neighbours(120.0));

        assert_eq!(tempo, MeasuredTempo::NONE);
    }

    #[test]
    fn no_choice_to_make_on_a_steady_beat_is_sure() {
        let bpms = candidates(&[124.0, 93.0]);

        let tempo = MeasuredTempo::choose(beat(&bpms, 0.5, 4.0), SuggestedTempos::default());

        assert_eq!(tempo, sure(124.0));
    }

    #[test]
    fn no_voters_leaves_an_octave_choice_an_estimate() {
        let bpms = candidates(&[168.0, 84.0]);

        let tempo = MeasuredTempo::choose(beat(&bpms, 0.5, 3.0), SuggestedTempos::default());

        assert_eq!(tempo, estimate(84.0));
    }
}

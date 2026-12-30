//! How intense a whole track is, which sets where its curve sits. The curve's
//! shape comes from comparing the track with itself; its level comes from here.

use crate::features::intensity::{IntensityCurve, bend};
use crate::features::intensity_ingredients::share_of;
use crate::features::intensity_movement::moved_to;

const ONSETS_WEIGHT: f64 = 0.35;
const DENSITY_WEIGHT: f64 = 0.25;
const PERCUSSIVE_WEIGHT: f64 = 0.20;
const TEMPO_WEIGHT: f64 = 0.20;

/// Crest factors from sparse hits with space between them to a full sound, in
/// dB.
const DENSITY_SPAN_DB: (f64, f64) = (20.0, 9.0);

/// Tempos from slow to fast, in BPM.
const TEMPO_SPAN_BPM: (f64, f64) = (70.0, 130.0);

/// What the whole track sounds like, apart from its tempo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelIngredients {
    /// The mean of the parts' percussive ingredient, from 0 to 1.
    pub percussive: f64,
    /// The mean of the parts' onsets ingredient, from 0 to 1.
    pub onsets: f64,
    /// Peak-to-RMS ratio over the whole track, in dB.
    pub crest_factor: f64,
}

impl LevelIngredients {
    /// The track's level from 0 to 100. Without a tempo the other ingredients
    /// carry its weight, so the track does not count as a slow one.
    fn level(&self, bpm: Option<f64>) -> f64 {
        let sound = ONSETS_WEIGHT * self.onsets
            + DENSITY_WEIGHT * share_of(DENSITY_SPAN_DB, self.crest_factor)
            + PERCUSSIVE_WEIGHT * self.percussive;
        let raw = match bpm {
            Some(bpm) => sound + TEMPO_WEIGHT * share_of(TEMPO_SPAN_BPM, bpm),
            None => sound / (1.0 - TEMPO_WEIGHT),
        };
        100.0 * bend(raw)
    }
}

/// What analysis measured of a track's intensity. The curve to show also
/// depends on the track's tempo, which can change without a new analysis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasuredIntensity {
    curve: IntensityCurve,
    ingredients: LevelIngredients,
}

impl MeasuredIntensity {
    pub fn new(curve: IntensityCurve, ingredients: LevelIngredients) -> Self {
        Self { curve, ingredients }
    }

    /// The curve to show for the track at the tempo shown for it.
    pub fn at_tempo(&self, bpm: Option<f64>) -> IntensityCurve {
        moved_to(&self.curve, self.ingredients.level(bpm))
    }

    /// The whole track's level from 0 to 100, from its sound alone.
    pub fn level_without_tempo(&self) -> f64 {
        self.ingredients.level(None)
    }

    /// The curve before it is moved to the track's level.
    pub(crate) fn uncorrected_curve(&self) -> &IntensityCurve {
        &self.curve
    }

    pub(crate) fn ingredients(&self) -> &LevelIngredients {
        &self.ingredients
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::intensity::INTENSITY_PARTS;

    const MODERATE: LevelIngredients = LevelIngredients {
        percussive: 0.5,
        onsets: 0.5,
        crest_factor: 14.0,
    };

    #[test]
    fn a_slower_track_has_a_lower_level() {
        assert!(MODERATE.level(Some(75.0)) < MODERATE.level(Some(125.0)));
    }

    #[test]
    fn a_sparser_track_has_a_lower_level() {
        let sparse = LevelIngredients {
            crest_factor: 19.0,
            ..MODERATE
        };
        let full = LevelIngredients {
            crest_factor: 10.0,
            ..MODERATE
        };

        assert!(sparse.level(Some(100.0)) < full.level(Some(100.0)));
    }

    #[test]
    fn a_track_without_a_tempo_is_not_scored_as_a_slow_one() {
        assert!(MODERATE.level(None) > MODERATE.level(Some(60.0)));
    }

    #[test]
    fn the_same_measurement_is_calmer_at_a_slower_tempo() {
        let measured =
            MeasuredIntensity::new(IntensityCurve::new([50.0; INTENSITY_PARTS]), MODERATE);

        let slow = measured.at_tempo(Some(75.0)).overall();
        let fast = measured.at_tempo(Some(125.0)).overall();

        assert!(slow < fast, "slow {slow} fast {fast}");
    }
}

//! The tempo a song's intensity suggests. Far too rough to show, but enough to
//! say which of a beat's half and double is likelier.

use crate::features::MeasuredIntensity;

/// The tempo suggested for the calmest song, in BPM.
const CALMEST_BPM: f64 = 58.0;

/// Points of intensity that double the tempo suggested. Fitted, with
/// [`CALMEST_BPM`], to 217 songs whose tempo is known.
const POINTS_PER_OCTAVE: f64 = 74.0;

/// Reads the intensity measured without a tempo, never the one shown, so that
/// a tempo cannot take part in its own choice.
pub fn tempo_suggested_by(intensity: &MeasuredIntensity) -> f64 {
    suggested_at(intensity.level_without_tempo())
}

fn suggested_at(level: f64) -> f64 {
    CALMEST_BPM * (level / POINTS_PER_OCTAVE).exp2()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_calm_song_suggests_a_slow_tempo() {
        assert!((suggested_at(0.0) - 58.0).abs() < 1e-9);
    }

    #[test]
    fn an_intense_song_suggests_a_fast_tempo() {
        assert!((suggested_at(74.0) - 116.0).abs() < 1e-9);
    }
}

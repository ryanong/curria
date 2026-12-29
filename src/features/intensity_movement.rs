//! Moving a curve to a level while keeping its ups and downs.

use crate::features::intensity::IntensityCurve;

/// Height below which a lowered part eases towards 0 instead of reaching it.
const SOFT_FLOOR: f64 = 10.0;

/// The curve moved so that its overall intensity is about `level`. The order
/// of its parts is kept, and a silent part stays at 0.
pub(crate) fn moved_to(curve: &IntensityCurve, level: f64) -> IntensityCurve {
    let mean = f64::from(curve.overall());
    IntensityCurve::new(curve.parts().map(|part| {
        if part == 0.0 {
            return 0.0;
        }
        moved_part(f64::from(part), mean, level).clamp(0.0, 100.0) as f32
    }))
}

fn moved_part(part: f64, mean: f64, level: f64) -> f64 {
    let shifted = above_the_floor(part + level - mean);
    if level <= mean {
        return shifted;
    }
    (shifted + raised_within_headroom(part, mean, level)) / 2.0
}

fn above_the_floor(height: f64) -> f64 {
    if height >= SOFT_FLOOR {
        return height;
    }
    SOFT_FLOOR * ((height - SOFT_FLOOR) / SOFT_FLOOR).exp()
}

/// Raises a part less the closer it is to the top, so high parts keep their
/// differences.
fn raised_within_headroom(part: f64, mean: f64, level: f64) -> f64 {
    part + (level - mean) * (100.0 - part) / (100.0 - mean)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::intensity::INTENSITY_PARTS;

    /// Mostly 50, with a dip, a lower dip and a peak.
    fn hilly() -> IntensityCurve {
        let mut parts = [50.0; INTENSITY_PARTS];
        parts[10] = 20.0;
        parts[20] = 15.0;
        parts[30] = 80.0;
        IntensityCurve::new(parts)
    }

    fn assert_same_order(curve: &IntensityCurve) {
        let parts = curve.parts();
        assert!(
            parts[20] < parts[10] && parts[10] < parts[0] && parts[0] < parts[30],
            "{parts:?}"
        );
    }

    #[test]
    fn a_raised_curve_keeps_its_peaks_and_dips() {
        let raised = moved_to(&hilly(), 75.0);

        assert!(raised.overall() > hilly().overall());
        assert_same_order(&raised);
    }

    #[test]
    fn a_lowered_curve_keeps_its_peaks_and_dips() {
        let lowered = moved_to(&hilly(), 25.0);

        assert!(lowered.overall() < hilly().overall());
        assert_same_order(&lowered);
    }

    #[test]
    fn a_part_lowered_past_its_own_height_stays_above_zero() {
        let lowered = moved_to(&hilly(), 20.0);

        assert!(lowered.parts()[20] > 0.0);
        assert_same_order(&lowered);
    }

    #[test]
    fn a_silent_part_stays_silent() {
        let mut parts = [50.0; INTENSITY_PARTS];
        parts[59] = 0.0;

        let raised = moved_to(&IntensityCurve::new(parts), 80.0);

        assert_eq!(raised.parts()[59], 0.0);
    }
}

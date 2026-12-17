use super::{Rgb, intensity_colour};

const SHORTEST: f32 = 0.03;

/// How a song's intensity shape looks at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slice {
    pub height: f32,
    pub colour: Rgb,
}

/// The shape at a moment between 0, the song's start, and 1, its end. Each
/// measured part counts at its middle, and a curve joins one middle to the next.
pub fn slice_at(intensity: &[f32], moment: f32) -> Slice {
    let intensity = intensity_at(intensity, moment);
    Slice {
        height: (intensity / 100.0).clamp(SHORTEST, 1.0),
        colour: intensity_colour(intensity),
    }
}

fn intensity_at(intensity: &[f32], moment: f32) -> f32 {
    let last = intensity.len() - 1;
    let along = (moment * intensity.len() as f32 - 0.5).clamp(0.0, last as f32);
    let before = along.floor() as usize;
    let after = (before + 1).min(last);
    let (from, to) = (intensity[before], intensity[after]);
    let (leaving, arriving) = (steepness(intensity, before), steepness(intensity, after));
    let t = along.fract();
    let eased = t * t * (3.0 - 2.0 * t);
    from + (to - from) * eased + leaving * t * (1.0 - t) * (1.0 - t) - arriving * t * t * (1.0 - t)
}

/// How steeply the curve passes through a part. It is level at every peak and
/// dip, so the curve never shows more or less than was measured.
fn steepness(intensity: &[f32], part: usize) -> f32 {
    if part == 0 || part == intensity.len() - 1 {
        return 0.0;
    }
    let rise_before = intensity[part] - intensity[part - 1];
    let rise_after = intensity[part + 1] - intensity[part];
    if rise_before * rise_after <= 0.0 {
        0.0
    } else {
        2.0 * rise_before * rise_after / (rise_before + rise_after)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_intensity_gives_an_equal_height_and_colour_in_any_song() {
        let steady = slice_at(&[30.0, 60.0, 30.0], 0.0);
        let building = slice_at(&[10.0, 30.0, 90.0], 0.5);

        assert_eq!(steady, building);
    }

    #[test]
    fn between_two_parts_the_shape_is_between_them() {
        let halfway = slice_at(&[20.0, 60.0], 0.5);

        assert_eq!(halfway, slice_at(&[40.0], 0.0));
    }

    #[test]
    fn a_part_shows_its_own_intensity_at_its_middle() {
        assert_eq!(slice_at(&[20.0, 70.0], 0.25), slice_at(&[20.0], 0.0));
    }

    #[test]
    fn the_curve_does_not_rise_above_a_peak() {
        let between_equal_peaks = slice_at(&[10.0, 60.0, 60.0, 10.0], 0.5);

        assert_eq!(between_equal_peaks, slice_at(&[60.0], 0.0));
    }

    #[test]
    fn the_shape_ends_on_the_last_part() {
        assert_eq!(slice_at(&[20.0, 70.0], 1.0), slice_at(&[70.0], 0.0));
    }

    #[test]
    fn silence_still_leaves_a_line() {
        assert!(slice_at(&[0.0], 0.0).height > 0.0);
    }
}

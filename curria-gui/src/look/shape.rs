use super::{Rgb, intensity_colour};

const SHORTEST: f32 = 0.03;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Column {
    pub height: f32,
    pub colour: Rgb,
}

pub fn columns(intensity: Option<&[f32]>) -> Vec<Column> {
    intensity
        .unwrap_or_default()
        .iter()
        .map(|&part| Column {
            height: (part / 100.0).clamp(SHORTEST, 1.0),
            colour: intensity_colour(part),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_without_a_shape_draws_no_columns() {
        assert!(columns(None).is_empty());
    }

    #[test]
    fn equal_intensity_gives_an_equal_height_and_colour_in_any_song() {
        let steady = columns(Some(&[30.0, 60.0, 30.0]));
        let building = columns(Some(&[10.0, 30.0, 90.0]));

        assert_eq!(steady[0], building[1]);
    }

    #[test]
    fn a_more_intense_part_stands_taller() {
        let shape = columns(Some(&[20.0, 70.0]));

        assert!(shape[1].height > shape[0].height);
    }

    #[test]
    fn silence_still_leaves_a_line() {
        assert!(columns(Some(&[0.0]))[0].height > 0.0);
    }
}

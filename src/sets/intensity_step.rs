//! How much more or less intense than another song the next one should be.

use crate::sets::next_song::SIMILAR_WITHIN;

/// Overall intensity, on its 0–100 scale, that each step stands for.
const POINTS_PER_STEP: f32 = 4.0;

/// From −10, much calmer, through 0, similar, to +10, much more intense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntensityStep(i8);

impl IntensityStep {
    pub const HIGHEST: Self = Self(10);
    pub const LOWEST: Self = Self(-10);

    /// `None` when `step` is not from −10 to 10.
    pub fn new(step: i8) -> Option<Self> {
        (Self::LOWEST.0..=Self::HIGHEST.0)
            .contains(&step)
            .then_some(Self(step))
    }

    /// Every step, the most intense first.
    pub fn all() -> impl Iterator<Item = Self> {
        (Self::LOWEST.0..=Self::HIGHEST.0).rev().map(Self)
    }

    /// `+5`, `0` or `−5`.
    pub fn number(self) -> String {
        match self.0 {
            0 => "0".into(),
            up @ 1.. => format!("+{up}"),
            down => format!("−{}", down.unsigned_abs()),
        }
    }

    /// What the steps worth naming mean.
    pub fn meaning(self) -> Option<&'static str> {
        match self.0 {
            10 => Some("Much more intense"),
            5 => Some("More intense"),
            0 => Some("Similar"),
            -5 => Some("Calmer"),
            -10 => Some("Much calmer"),
            _ => None,
        }
    }

    /// Whether a song of intensity `next` is about this far from `from`. The
    /// highest and lowest steps take in everything beyond them too.
    pub fn fits(self, from: f32, next: f32) -> bool {
        let past_target = next - self.target(from);
        match self {
            Self::HIGHEST => past_target >= -SIMILAR_WITHIN,
            Self::LOWEST => past_target <= SIMILAR_WITHIN,
            _ => past_target.abs() <= SIMILAR_WITHIN,
        }
    }

    /// The intensity this step from `from` aims at.
    pub fn target(self, from: f32) -> f32 {
        from + f32::from(self.0) * POINTS_PER_STEP
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(step: i8) -> IntensityStep {
        IntensityStep::new(step).unwrap()
    }

    #[test]
    fn five_up_takes_songs_around_twenty_points_more_intense() {
        assert!(step(5).fits(40.0, 54.0));
        assert!(step(5).fits(40.0, 66.0));
        assert!(!step(5).fits(40.0, 53.5));
        assert!(!step(5).fits(40.0, 66.5));
    }

    #[test]
    fn five_down_takes_songs_around_twenty_points_calmer() {
        assert!(step(-5).fits(60.0, 34.0));
        assert!(step(-5).fits(60.0, 46.0));
        assert!(!step(-5).fits(60.0, 33.5));
        assert!(!step(-5).fits(60.0, 46.5));
    }

    #[test]
    fn zero_takes_songs_within_six_points() {
        assert!(step(0).fits(40.0, 34.0));
        assert!(step(0).fits(40.0, 46.0));
        assert!(!step(0).fits(40.0, 46.5));
    }

    #[test]
    fn the_highest_step_takes_everything_more_intense_than_it() {
        assert!(step(10).fits(40.0, 74.0));
        assert!(step(10).fits(40.0, 100.0));
        assert!(!step(10).fits(40.0, 73.5));
    }

    #[test]
    fn the_lowest_step_takes_everything_calmer_than_it() {
        assert!(step(-10).fits(60.0, 26.0));
        assert!(step(-10).fits(60.0, 0.0));
        assert!(!step(-10).fits(60.0, 26.5));
    }

    #[test]
    fn a_step_past_ten_is_refused() {
        assert_eq!(IntensityStep::new(11), None);
        assert_eq!(IntensityStep::new(-11), None);
    }

    #[test]
    fn steps_are_listed_from_most_intense_to_calmest() {
        let numbers: Vec<_> = IntensityStep::all().map(IntensityStep::number).collect();

        assert_eq!(numbers.len(), 21);
        assert_eq!(numbers[0], "+10");
        assert_eq!(numbers[10], "0");
        assert_eq!(numbers[20], "−10");
    }
}

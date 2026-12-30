//! How intense a song is, from 1 to 10, to choose songs by.

/// The overall intensity at and below which every song is as calm as can be.
pub const CALMEST: f32 = 10.0;

/// The overall intensity from which every song is as intense as can be.
pub const MOST_INTENSE: f32 = 85.0;

const LEVELS: u8 = 10;

/// From 1, the calmest, to 10, the most intense, in equal parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntensityLevel(u8);

impl IntensityLevel {
    pub const LOWEST: Self = Self(1);
    pub const HIGHEST: Self = Self(LEVELS);

    /// `None` when `level` is not from 1 to 10.
    pub fn new(level: u8) -> Option<Self> {
        (1..=LEVELS).contains(&level).then_some(Self(level))
    }

    /// The level of a song of this overall intensity.
    pub fn of(intensity: f32) -> Self {
        let along = (intensity - CALMEST) / (MOST_INTENSE - CALMEST);
        let levels_below = (along * f32::from(LEVELS)).floor();
        Self(levels_below.clamp(0.0, f32::from(LEVELS - 1)) as u8 + 1)
    }

    /// Every level, the calmest first.
    pub fn all() -> impl Iterator<Item = Self> {
        (1..=LEVELS).map(Self)
    }

    pub fn number(self) -> u8 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_split_the_scale_evenly() {
        assert_eq!(IntensityLevel::of(17.4).number(), 1);
        assert_eq!(IntensityLevel::of(17.5).number(), 2);
        assert_eq!(IntensityLevel::of(47.5).number(), 6);
        assert_eq!(IntensityLevel::of(77.5).number(), 10);
    }

    #[test]
    fn intensities_past_the_ends_take_the_end_levels() {
        assert_eq!(IntensityLevel::of(0.0), IntensityLevel::LOWEST);
        assert_eq!(IntensityLevel::of(100.0), IntensityLevel::HIGHEST);
    }

    #[test]
    fn a_level_outside_one_to_ten_is_refused() {
        assert_eq!(IntensityLevel::new(0), None);
        assert_eq!(IntensityLevel::new(11), None);
    }
}

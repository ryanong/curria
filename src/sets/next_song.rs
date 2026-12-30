//! Finding the song to play after another: by how intense it is next to it,
//! and whether their keys mix.

use crate::features::MusicalKey;

/// How far apart, in overall intensity, two songs still count as similar.
pub const SIMILAR_WITHIN: f32 = 6.0;

/// Which way the next song should go from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Similar,
    MoreIntense,
    Calmer,
}

impl Direction {
    pub const ALL: [Direction; 3] = [Self::Similar, Self::MoreIntense, Self::Calmer];

    pub fn name(self) -> &'static str {
        match self {
            Self::Similar => "Similar",
            Self::MoreIntense => "More intense",
            Self::Calmer => "Calmer",
        }
    }

    /// Whether a song of intensity `next` goes this way from `from`.
    pub fn fits(self, from: f32, next: f32) -> bool {
        let rise = next - from;
        match self {
            Self::Similar => rise.abs() <= SIMILAR_WITHIN,
            Self::MoreIntense => rise > SIMILAR_WITHIN,
            Self::Calmer => rise < -SIMILAR_WITHIN,
        }
    }
}

/// How two keys mix, on the Camelot wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyFit {
    Same,
    /// One step round the wheel, or the same number with the other letter.
    Blends,
    Apart,
}

impl KeyFit {
    /// `Apart` when either key is unknown, so it says nothing.
    pub fn between(a: Option<MusicalKey>, b: Option<MusicalKey>) -> Self {
        let (Some(a), Some(b)) = (a, b) else {
            return Self::Apart;
        };
        let steps = (a.hour() + 12 - b.hour()) % 12;
        match (steps, a.is_major() == b.is_major()) {
            (0, true) => Self::Same,
            (0, false) | (1 | 11, true) => Self::Blends,
            _ => Self::Apart,
        }
    }

    /// What the library shows after the key: " same key", " blends" or nothing.
    pub fn note(self) -> &'static str {
        match self {
            Self::Same => "same key",
            Self::Blends => "blends",
            Self::Apart => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(a: &str, b: &str) -> KeyFit {
        KeyFit::between(MusicalKey::read(a), MusicalKey::read(b))
    }

    #[test]
    fn songs_within_six_points_are_similar() {
        assert!(Direction::Similar.fits(50.0, 56.0));
        assert!(!Direction::Similar.fits(50.0, 56.5));
    }

    #[test]
    fn more_intense_is_more_than_six_points_up() {
        assert!(Direction::MoreIntense.fits(50.0, 57.0));
        assert!(!Direction::MoreIntense.fits(50.0, 55.0));
    }

    #[test]
    fn calmer_is_more_than_six_points_down() {
        assert!(Direction::Calmer.fits(50.0, 43.0));
        assert!(!Direction::Calmer.fits(50.0, 45.0));
    }

    #[test]
    fn the_same_code_is_the_same_key() {
        assert_eq!(fit("8A", "8A"), KeyFit::Same);
    }

    #[test]
    fn one_step_round_the_wheel_blends_even_from_twelve_to_one() {
        assert_eq!(fit("12A", "1A"), KeyFit::Blends);
    }

    #[test]
    fn the_same_number_with_the_other_letter_blends() {
        assert_eq!(fit("8A", "8B"), KeyFit::Blends);
    }

    #[test]
    fn two_steps_apart_do_not_mix() {
        assert_eq!(fit("8A", "10A"), KeyFit::Apart);
    }

    #[test]
    fn an_unknown_key_says_nothing() {
        assert_eq!(KeyFit::between(None, MusicalKey::read("8A")), KeyFit::Apart);
    }
}

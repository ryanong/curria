//! Finding the song to play after another: by how intense it is next to it,
//! and whether their keys mix.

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
    pub fn between(a: Option<&str>, b: Option<&str>) -> Self {
        let (Some(a), Some(b)) = (a.and_then(wheel_place), b.and_then(wheel_place)) else {
            return Self::Apart;
        };
        let steps = (a.0 + 12 - b.0) % 12;
        match (steps, a.1 == b.1) {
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

/// "8A" as (7, 'A'): its hour from 0, and its letter.
fn wheel_place(code: &str) -> Option<(u8, char)> {
    let letter = code.chars().last()?.to_ascii_uppercase();
    let hour: u8 = code[..code.len() - 1].parse().ok()?;
    ((1..=12).contains(&hour) && matches!(letter, 'A' | 'B')).then_some((hour - 1, letter))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(KeyFit::between(Some("8A"), Some("8A")), KeyFit::Same);
    }

    #[test]
    fn one_step_round_the_wheel_blends_even_from_twelve_to_one() {
        assert_eq!(KeyFit::between(Some("12A"), Some("1A")), KeyFit::Blends);
    }

    #[test]
    fn the_same_number_with_the_other_letter_blends() {
        assert_eq!(KeyFit::between(Some("8A"), Some("8B")), KeyFit::Blends);
    }

    #[test]
    fn two_steps_apart_do_not_mix() {
        assert_eq!(KeyFit::between(Some("8A"), Some("10A")), KeyFit::Apart);
    }

    #[test]
    fn an_unknown_key_says_nothing() {
        assert_eq!(KeyFit::between(None, Some("8A")), KeyFit::Apart);
    }
}

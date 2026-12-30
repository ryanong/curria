use curria::ListedTrack;

const FOUR_MINUTES: f64 = 240.0;
const SEVEN_MINUTES: f64 = 420.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LengthFilter {
    Under4,
    From4To7,
    Over7,
}

impl LengthFilter {
    pub const ALL: [Self; 3] = [Self::Under4, Self::From4To7, Self::Over7];

    /// By the length shown, in whole seconds.
    pub fn keeps(self, song: &ListedTrack) -> bool {
        let Some(seconds) = song.track.source.duration_secs.map(f64::round) else {
            return false;
        };
        match self {
            Self::Under4 => seconds < FOUR_MINUTES,
            Self::From4To7 => (FOUR_MINUTES..=SEVEN_MINUTES).contains(&seconds),
            Self::Over7 => seconds > SEVEN_MINUTES,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Under4 => "Under 4 min",
            Self::From4To7 => "4 to 7 min",
            Self::Over7 => "Over 7 min",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            Self::Under4 => "< 4 min",
            Self::From4To7 => "4–7 min",
            Self::Over7 => "> 7 min",
        }
    }
}

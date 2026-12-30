use curria::ListedTrack;
use curria::features::MusicalKey;
use curria::infra::config::KeyNotation;

use super::super::RowKey;
use super::super::row_key::shown_key;
use super::FittedTo;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KeyFilter {
    #[default]
    Any,
    Is(MusicalKey),
    /// The same key as the songs to fit, or one that blends with it.
    Blends,
}

impl KeyFilter {
    pub fn is_on(self, fitted: &FittedTo) -> bool {
        match self {
            Self::Any => false,
            Self::Is(_) => true,
            Self::Blends => fitted.has_key(),
        }
    }

    pub fn keeps(self, song: &ListedTrack, fitted: &FittedTo) -> bool {
        match self {
            Self::Is(key) => shown_key(song) == Some(key),
            Self::Blends if fitted.has_key() => fitted.blends(shown_key(song)),
            Self::Any | Self::Blends => true,
        }
    }

    pub fn words(self, notation: KeyNotation) -> String {
        match self {
            Self::Any => "Any key".into(),
            Self::Is(key) => RowKey::Known(key).words(notation),
            Self::Blends => "Blends".into(),
        }
    }
}

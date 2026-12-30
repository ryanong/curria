//! The key a song's row shows, written in the notation the user chose.

use curria::ListedTrack;
use curria::features::MusicalKey;
use curria::infra::config::KeyNotation;

/// Sorts round the Camelot wheel, with words that are no key last.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RowKey {
    Known(MusicalKey),
    /// What the song's file says, when it cannot be read as a key.
    Unread(String),
}

impl RowKey {
    /// The measured key, or else the one from the song's file.
    pub fn of(listed: &ListedTrack) -> Option<Self> {
        listed.key.map(Self::Known).or_else(|| {
            let words = listed.track.tags.key.as_deref()?.trim();
            (!words.is_empty()).then(|| Self::from_file(words))
        })
    }

    fn from_file(words: &str) -> Self {
        match MusicalKey::read(words) {
            Some(key) => Self::Known(key),
            None => Self::Unread(words.to_string()),
        }
    }

    /// One line for each notation chosen, the Camelot code first.
    pub fn lines(&self, notation: KeyNotation) -> Vec<String> {
        match self {
            Self::Known(key) => lines_of(*key, notation),
            Self::Unread(words) => vec![words.clone()],
        }
    }

    /// "8A", "Am" or, side by side, "8A Am".
    pub fn words(&self, notation: KeyNotation) -> String {
        self.lines(notation).join(" ")
    }
}

/// The key a song's row shows, where it can be read as one.
pub(super) fn shown_key(listed: &ListedTrack) -> Option<MusicalKey> {
    match RowKey::of(listed)? {
        RowKey::Known(key) => Some(key),
        RowKey::Unread(_) => None,
    }
}

fn lines_of(key: MusicalKey, notation: KeyNotation) -> Vec<String> {
    match notation {
        KeyNotation::Camelot => vec![key.camelot()],
        KeyNotation::Musical => vec![key.musical().to_string()],
        KeyNotation::Both => vec![key.camelot(), key.musical().to_string()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;

    fn from_file(words: &str) -> Option<RowKey> {
        let mut song = listed(1, &[]);
        song.track.tags.key = Some(words.into());
        RowKey::of(&song)
    }

    #[test]
    fn the_measured_key_is_shown_before_the_files() {
        let mut song = listed(1, &[]);
        song.key = MusicalKey::read("8A");
        song.track.tags.key = Some("Cm".into());

        let key = RowKey::of(&song).unwrap();

        assert_eq!(key.words(KeyNotation::Camelot), "8A");
    }

    #[test]
    fn a_musical_key_in_the_file_is_shown_as_chosen() {
        let key = from_file("Cm").unwrap();

        assert_eq!(key.words(KeyNotation::Camelot), "5A");
        assert_eq!(key.words(KeyNotation::Musical), "Cm");
        assert_eq!(key.words(KeyNotation::Both), "5A Cm");
    }

    #[test]
    fn a_key_in_the_file_is_spelled_currias_way() {
        let key = from_file("G#m").unwrap();

        assert_eq!(key.words(KeyNotation::Musical), "Abm");
    }

    #[test]
    fn words_that_are_no_key_are_shown_as_they_are() {
        let key = from_file("atonal").unwrap();

        for notation in KeyNotation::ALL {
            assert_eq!(key.lines(notation), ["atonal"]);
        }
    }

    #[test]
    fn a_song_with_no_key_shows_none() {
        assert_eq!(RowKey::of(&listed(1, &[])), None);
        assert_eq!(from_file(" "), None);
    }
}

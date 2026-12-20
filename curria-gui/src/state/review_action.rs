use crate::keyboard::TagKeys;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewAction {
    /// Move the nth tag on to its next answer.
    StepTag(usize),
    /// Switch the nth sound tag on or off for the open song.
    ToggleSound(usize),
    Confirm,
    Skip,
    ClearAnswer,
    PreviousSong,
    NextSong,
}

/// A key the user pressed, as the toolkit reports it.
#[derive(Debug, Clone, Copy)]
pub struct KeyPress<'a> {
    pub name: &'a str,
    /// What the key types in the current layout.
    pub types: Option<&'a str>,
}

impl ReviewAction {
    /// What a key does on the New songs screen: numbers answer tags, the
    /// right hand's letters switch sound tags. While the user is typing a
    /// tag's name, every key belongs to the name.
    pub fn for_key(press: KeyPress, sound_keys: &TagKeys, typing_name: bool) -> Option<Self> {
        if typing_name {
            return None;
        }
        match press.name {
            "enter" => Some(Self::Confirm),
            "up" => Some(Self::PreviousSong),
            "down" => Some(Self::NextSong),
            _ => TagKeys::numbers()
                .tag_for(press.name)
                .map(Self::StepTag)
                .or_else(|| sound_keys.tag_for(press.types?).map(Self::ToggleSound)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENTER: KeyPress = KeyPress {
        name: "enter",
        types: Some("\n"),
    };

    fn letter(letter: &str) -> KeyPress<'_> {
        KeyPress {
            name: letter,
            types: Some(letter),
        }
    }

    #[test]
    fn the_first_tag_has_the_key_1() {
        let action = ReviewAction::for_key(letter("1"), &TagKeys::right_hand_qwerty(), false);

        assert_eq!(action, Some(ReviewAction::StepTag(0)));
    }

    #[test]
    fn the_tenth_tag_has_the_key_0() {
        let action = ReviewAction::for_key(letter("0"), &TagKeys::right_hand_qwerty(), false);

        assert_eq!(action, Some(ReviewAction::StepTag(9)));
    }

    #[test]
    fn the_third_sound_tag_has_the_key_i() {
        let action = ReviewAction::for_key(letter("i"), &TagKeys::right_hand_qwerty(), false);

        assert_eq!(action, Some(ReviewAction::ToggleSound(2)));
    }

    #[test]
    fn enter_confirms() {
        let action = ReviewAction::for_key(ENTER, &TagKeys::right_hand_qwerty(), false);

        assert_eq!(action, Some(ReviewAction::Confirm));
    }

    #[test]
    fn an_arrow_changes_song_though_it_types_nothing() {
        let down = KeyPress {
            name: "down",
            types: None,
        };

        let action = ReviewAction::for_key(down, &TagKeys::right_hand_qwerty(), false);

        assert_eq!(action, Some(ReviewAction::NextSong));
    }

    #[test]
    fn keys_do_nothing_while_a_name_is_typed() {
        let keys = TagKeys::right_hand_qwerty();

        assert_eq!(ReviewAction::for_key(letter("q"), &keys, true), None);
        assert_eq!(ReviewAction::for_key(ENTER, &keys, true), None);
    }

    #[test]
    fn a_left_hand_letter_does_nothing() {
        let action = ReviewAction::for_key(letter("q"), &TagKeys::right_hand_qwerty(), false);

        assert_eq!(action, None);
    }
}

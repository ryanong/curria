//! The keys tags and sound tags have on the New songs screen. They belong to
//! positions on the keyboard, so their letters depend on the user's layout.

#[cfg(target_os = "macos")]
mod mac_layout;

#[cfg(target_os = "macos")]
pub use mac_layout::Layout;

/// Tags on New songs have the number keys, 1 to 9 then 0.
pub const KEYED_TAGS: usize = 10;
/// Sound tags on New songs have the right hand's letters.
pub const KEYED_SOUNDS: usize = 11;

const NUMBERS: &str = "1234567890";
const RIGHT_HAND_QWERTY: &str = "YUIOPHJKLNM";

/// The characters at a row of keyboard positions. Each position's character
/// depends on the user's layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagKeys(Vec<Option<char>>);

impl TagKeys {
    /// The number row, which every layout keeps in place.
    pub fn numbers() -> Self {
        Self(NUMBERS.chars().map(Some).collect())
    }

    pub fn right_hand_qwerty() -> Self {
        Self(RIGHT_HAND_QWERTY.chars().map(Some).collect())
    }

    /// The right hand's letters in the layout in use. Call it on the main
    /// thread.
    #[cfg(target_os = "macos")]
    pub fn right_hand_of_current_layout() -> Self {
        Layout::current().map_or_else(Self::right_hand_qwerty, |layout| {
            Self::right_hand_of(&layout)
        })
    }

    #[cfg(not(target_os = "macos"))]
    pub fn right_hand_of_current_layout() -> Self {
        Self::right_hand_qwerty()
    }

    #[cfg(target_os = "macos")]
    pub fn right_hand_of(layout: &Layout) -> Self {
        Self(
            mac_layout::RIGHT_HAND
                .iter()
                .map(|&key| layout.letter_at(key))
                .collect(),
        )
    }

    /// The character to show on the nth tag, if it has a key.
    pub fn letter(&self, nth: usize) -> Option<char> {
        self.0.get(nth).copied().flatten()
    }

    /// Which tag the key that types `typed` belongs to.
    pub fn tag_for(&self, typed: &str) -> Option<usize> {
        let typed = typed.to_uppercase();
        self.0
            .iter()
            .position(|letter| letter.is_some_and(|letter| typed == letter.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_eleventh_tag_has_no_number() {
        let keys = TagKeys::numbers();

        assert_eq!(keys.letter(9), Some('0'));
        assert_eq!(keys.letter(10), None);
    }
}

//! The keys tags have on the New songs screen. They belong to positions on the
//! keyboard, so their letters depend on the user's layout.

#[cfg(target_os = "macos")]
mod mac_layout;

#[cfg(target_os = "macos")]
pub use mac_layout::Layout;

pub const KEYED_TAGS: usize = 15;

const QWERTY: &str = "QWERTASDFGZXCVB";

/// The letters at the left hand's 15 positions: five in the top row, then five
/// in the middle and five in the bottom row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagKeys([Option<char>; KEYED_TAGS]);

impl TagKeys {
    pub fn qwerty() -> Self {
        let mut letters = QWERTY.chars();
        Self(std::array::from_fn(|_| letters.next()))
    }

    /// The letters of the layout in use. Call it on the main thread.
    #[cfg(target_os = "macos")]
    pub fn of_current_layout() -> Self {
        Layout::current().map_or_else(Self::qwerty, |layout| Self::of(&layout))
    }

    #[cfg(not(target_os = "macos"))]
    pub fn of_current_layout() -> Self {
        Self::qwerty()
    }

    #[cfg(target_os = "macos")]
    pub fn of(layout: &Layout) -> Self {
        Self(mac_layout::LEFT_HAND.map(|key| layout.letter_at(key)))
    }

    /// The letter to show on the nth tag, if it has a key.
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
    fn a_sixteenth_tag_has_no_key() {
        let keys = TagKeys::qwerty();

        assert_eq!(keys.letter(14), Some('B'));
        assert_eq!(keys.letter(15), None);
    }
}

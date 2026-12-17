//! Asks macOS which letters a keyboard layout has at given positions.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2_core_foundation::{CFArray, CFData, CFDictionary, CFRetained, CFString, CFType};

type KeyCode = u16;

/// The virtual key codes of Q W E R T, A S D F G and Z X C V B on a US
/// keyboard. A code names a position, whatever the layout types there.
pub(super) const LEFT_HAND: [KeyCode; super::KEYED_TAGS] =
    [12, 13, 14, 15, 17, 0, 1, 2, 3, 5, 6, 7, 8, 9, 11];

const KEY_DOWN: u16 = 0;
const NO_MODIFIERS: u32 = 0;
const NO_DEAD_KEYS: u32 = 1;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyUnicodeKeyLayoutData: &'static CFString;
    static kTISPropertyInputSourceID: &'static CFString;

    fn TISCopyCurrentKeyboardLayoutInputSource() -> Option<NonNull<CFType>>;
    fn TISCreateInputSourceList(
        properties: Option<&CFDictionary<CFString, CFString>>,
        include_all_installed: u8,
    ) -> Option<NonNull<CFArray<CFType>>>;
    fn TISGetInputSourceProperty(source: &CFType, key: &CFString) -> *const c_void;
    fn LMGetKbdType() -> u8;
    fn UCKeyTranslate(
        layout: *const u8,
        key: KeyCode,
        action: u16,
        modifiers: u32,
        keyboard_type: u32,
        options: u32,
        dead_key_state: *mut u32,
        capacity: usize,
        length: *mut usize,
        characters: *mut u16,
    ) -> i32;
}

/// What one keyboard layout types at each position.
pub struct Layout(Vec<u8>);

impl Layout {
    /// The layout in use. macOS only answers on the main thread.
    pub fn current() -> Option<Self> {
        let source = unsafe { TISCopyCurrentKeyboardLayoutInputSource() }?;
        // SAFETY: a "copy" function hands over a reference we must release.
        let source = unsafe { CFRetained::from_raw(source) };
        Self::of_source(&source)
    }

    /// An installed layout, by an ID such as `com.apple.keylayout.French`.
    /// macOS only answers on the main thread.
    pub fn installed(id: &str) -> Option<Self> {
        let wanted = CFDictionary::from_slices(
            &[unsafe { kTISPropertyInputSourceID }],
            &[&*CFString::from_str(id)],
        );
        let sources = unsafe { TISCreateInputSourceList(Some(&wanted), 1) }?;
        // SAFETY: a "create" function hands over a reference we must release.
        let sources = unsafe { CFRetained::from_raw(sources) };
        Self::of_source(&*sources.get(0)?)
    }

    fn of_source(source: &CFType) -> Option<Self> {
        let data = unsafe { TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData) };
        // SAFETY: this property is a CFData, or null for a source without a
        // layout, and lives as long as the source.
        let data = unsafe { data.cast::<CFData>().as_ref() }?;
        Some(Self(data.to_vec()))
    }

    /// The capital letter at a position, or nothing when it types no letter.
    pub(super) fn letter_at(&self, key: KeyCode) -> Option<char> {
        let typed = self.typed_at(key)?;
        let mut characters = typed.chars();
        match (characters.next(), characters.next()) {
            (Some(letter), None) if letter.is_alphabetic() => only_char(letter.to_uppercase()),
            _ => None,
        }
    }

    fn typed_at(&self, key: KeyCode) -> Option<String> {
        let (mut dead_key, mut length, mut characters) = (0, 0, [0_u16; 4]);
        // SAFETY: the bytes are a whole keyboard layout, and no more than the
        // given capacity is written.
        let status = unsafe {
            UCKeyTranslate(
                self.0.as_ptr(),
                key,
                KEY_DOWN,
                NO_MODIFIERS,
                u32::from(LMGetKbdType()),
                NO_DEAD_KEYS,
                &mut dead_key,
                characters.len(),
                &mut length,
                characters.as_mut_ptr(),
            )
        };
        (status == 0)
            .then(|| String::from_utf16(&characters[..length]).ok())
            .flatten()
    }
}

/// A letter whose capital is several letters, like ß, cannot be a label.
fn only_char(mut capital: impl Iterator<Item = char>) -> Option<char> {
    let first = capital.next();
    first.filter(|_| capital.next().is_none())
}

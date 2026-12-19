//! The letters at the right-hand positions of real macOS layouts. macOS answers
//! only on the main thread, which the usual test harness does not run tests on.

#[cfg(target_os = "macos")]
fn main() {
    use curria_gui::keyboard::{Layout, TagKeys};

    let letters_of = |layout: &str| {
        let layout = Layout::installed(layout).expect("macOS comes with this layout");
        let keys = TagKeys::right_hand_of(&layout);
        (0..11)
            .map(|nth| keys.letter(nth).unwrap_or('-'))
            .collect::<String>()
    };

    assert_eq!(letters_of("com.apple.keylayout.US"), "YUIOPHJKLNM");
    assert_eq!(letters_of("com.apple.keylayout.French"), "YUIOPHJKLN-");
    assert_eq!(letters_of("com.apple.keylayout.Dvorak"), "FGCRLDHTNBM");
    assert!(Layout::current().is_some());
    println!("keyboard layouts ... ok");
}

#[cfg(not(target_os = "macos"))]
fn main() {}

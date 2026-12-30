//! Words typed in the search box of the real main window. GPUI's macOS
//! platform runs only on the main thread, which the usual test harness does
//! not use.

mod support;

use std::time::Duration;

use curria_gui::workers::Event;
use support::window::Ui;

const LONGER_THAN_THE_PAUSE: Duration = Duration::from_millis(400);

/// The library with the search box focused, and searching by sound ready.
fn search_box(name: &str) -> Ui {
    let mut ui = Ui::with_songs(name, &["orion"]);
    ui.act(|state| state.apply(Event::SearchReady));
    ui.press("cmd-f");
    ui
}

fn sounds_are_searched_after_a_pause_in_typing() {
    let mut ui = search_box("search-pause");

    ui.type_words("orion");
    ui.wait(LONGER_THAN_THE_PAUSE);

    assert!(ui.read(|state| state.search().was_entered()));
}

fn only_names_are_searched_while_still_typing() {
    let mut ui = search_box("search-typing");

    ui.type_words("orion");

    assert!(ui.read(|state| state.search().awaits_sounds()));
}

fn return_searches_sounds_at_once() {
    let mut ui = search_box("search-return");
    ui.type_words("orion");

    ui.press("enter");

    assert!(ui.read(|state| state.search().was_entered()));
}

macro_rules! run {
    ($($case:ident),* $(,)?) => {
        $(
            $case();
            println!("{} ... ok", stringify!($case));
        )*
    };
}

#[cfg(target_os = "macos")]
fn main() {
    run![
        sounds_are_searched_after_a_pause_in_typing,
        only_names_are_searched_while_still_typing,
        return_searches_sounds_at_once,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}

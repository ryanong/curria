//! The menu on a song, and copying and pasting one, in the real main window.
//! GPUI's macOS platform runs only on the main thread, so these don't use the
//! test harness.

mod support;

use curria::catalog::TrackId;
use curria::sets::SetId;
use curria_gui::state::{Area, LibraryState};
use gpui_kit::ElementId;
use support::window::Ui;
use support::{TAG, library_of, library_suggesting, library_with_yes, open};

/// The songs "Ke Ahi" and "Love Song", and the empty sets "My set" and
/// "Friday", which is the latest.
fn ui_with_friday(name: &str) -> (Ui, SetId) {
    let path = library_of(name, &["Ke Ahi", "Love Song"]);
    let library = open(&path);
    library.create_set("My set", None).unwrap();
    let friday = library.create_set("Friday", None).unwrap().id;
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_panel().set().is_some());
    (ui, friday)
}

fn songs_in(ui: &mut Ui, set: SetId) -> Vec<TrackId> {
    ui.read(|state| {
        let entry = state.set_entries().iter().find(|entry| entry.id == set);
        entry.unwrap().songs.clone()
    })
}

fn row(list: &'static str, song: TrackId) -> ElementId {
    (list, song.0 as u64).into()
}

fn menu_is_open(ui: &mut Ui) -> bool {
    ui.bounds("song-menu").is_some()
}

// ── Opening it ──────────────────────────────────────────────────────────

fn a_right_click_acts_on_that_song_and_leaves_the_selection() {
    let (mut ui, friday) = ui_with_friday("menu-right-click");
    let (ke_ahi, love_song) = (ui.song("Ke Ahi"), ui.song("Love Song"));
    ui.act(|state| state.select_song(ke_ahi));

    ui.right_click(row("song", love_song));
    ui.until(LibraryState::knows_where_to_add);
    ui.press("up");
    ui.press("up");
    ui.press("right");
    ui.type_words("fri");
    ui.press("enter");

    ui.until(|state| state.set_entries().iter().any(|set| set.song_count == 1));
    assert_eq!(songs_in(&mut ui, friday), [love_song]);
    assert_eq!(ui.read(LibraryState::selected_id), Some(ke_ahi));
}

fn shift_f10_adds_the_selected_song_to_a_set_found_by_typing() {
    let (mut ui, friday) = ui_with_friday("menu-keys");
    let love_song = ui.song("Love Song");
    ui.act(|state| state.select_song(love_song));

    ui.press("shift-f10");
    ui.until(LibraryState::knows_where_to_add);
    ui.press("up");
    ui.press("up");
    ui.press("right");
    ui.type_words("fri");
    ui.press("enter");

    ui.until(|state| state.set_entries().iter().any(|set| set.song_count == 1));
    assert_eq!(songs_in(&mut ui, friday), [love_song]);
    assert!(!menu_is_open(&mut ui));
}

fn the_menu_opens_on_a_tags_screen() {
    let mut ui = Ui::on(library_with_yes("menu-tag", &["a"]));
    let a = ui.song("a");
    ui.act(|state| state.open_area(Area::PersonalTag(TAG.into())));

    ui.right_click(row("song", a));

    assert!(menu_is_open(&mut ui));
}

fn the_menu_opens_in_a_set_and_beside_it() {
    let (mut ui, friday) = ui_with_friday("menu-set");
    let (ke_ahi, love_song) = (ui.song("Ke Ahi"), ui.song("Love Song"));
    ui.act(|state| state.open_area(Area::Set(friday)));
    ui.act(|state| state.add_or_remove_song(ke_ahi));
    ui.settle();

    ui.right_click(row("set-song", ke_ahi));
    let in_set = menu_is_open(&mut ui);
    ui.press("escape");
    let closed = !menu_is_open(&mut ui);
    ui.right_click(row("narrow-row", love_song));

    assert!(in_set);
    assert!(closed);
    assert!(menu_is_open(&mut ui));
}

fn the_menu_opens_on_a_name_match() {
    let (mut ui, _) = ui_with_friday("menu-match");
    let love_song = ui.song("Love Song");
    ui.press("cmd-f");
    ui.type_words("love");
    ui.settle();

    ui.right_click(row("song", love_song));

    assert!(menu_is_open(&mut ui));
}

fn new_songs_has_no_menu() {
    let mut ui = Ui::with_songs("menu-new", &["a", "b"]);
    ui.until(|state| state.new_songs().open().is_some());
    ui.press("cmd-2");

    ui.press("shift-f10");

    assert!(!menu_is_open(&mut ui));
}

fn escape_closes_the_menu_and_the_arrows_move_through_songs_again() {
    let (mut ui, _) = ui_with_friday("menu-escape");
    ui.press("down");
    let before = ui.read(LibraryState::selected_id);

    ui.press("shift-f10");
    ui.press("escape");
    ui.press("down");

    assert!(!menu_is_open(&mut ui));
    assert_ne!(ui.read(LibraryState::selected_id), before);
}

fn an_answer_key_pressed_in_the_menu_answers_nothing() {
    let mut ui = Ui::on(library_suggesting("menu-answer", &["a", "b"]));
    let (a, b) = (ui.song("a"), ui.song("b"));
    ui.act(|state| state.open_suggestions_of(TAG.into()));
    ui.press("down");

    ui.right_click(row("song", b));
    ui.press("2");
    ui.settle();

    assert!(menu_is_open(&mut ui));
    assert_eq!(ui.read(|state| state.answer_in_open_tag(a)), None);
    assert_eq!(ui.read(LibraryState::selected_id), Some(a));
}

fn the_arrows_work_after_shift_f10_twice_and_escape() {
    let (mut ui, _) = ui_with_friday("menu-twice");
    ui.press("down");
    let before = ui.read(LibraryState::selected_id);

    ui.press("shift-f10");
    ui.press("shift-f10");
    ui.press("escape");
    ui.press("down");

    assert!(!menu_is_open(&mut ui));
    assert_ne!(ui.read(LibraryState::selected_id), before);
}

// ── Copy and paste ──────────────────────────────────────────────────────

fn a_song_copied_in_library_is_pasted_into_the_open_set() {
    let (mut ui, friday) = ui_with_friday("paste-set");
    let love_song = ui.song("Love Song");
    ui.act(|state| state.select_song(love_song));

    ui.press("cmd-c");
    ui.act(|state| state.open_area(Area::Set(friday)));
    ui.press("cmd-v");

    assert_eq!(songs_in(&mut ui, friday), [love_song]);
    assert_eq!(ui.clipboard_text().as_deref(), Some("Love Song"));
}

fn copy_in_the_menu_copies_the_song_it_is_on() {
    let (mut ui, _) = ui_with_friday("menu-copy");
    let (ke_ahi, love_song) = (ui.song("Ke Ahi"), ui.song("Love Song"));
    ui.act(|state| state.select_song(ke_ahi));

    ui.right_click(row("song", love_song));
    ui.press("down");
    ui.press("enter");

    assert_eq!(ui.clipboard_text().as_deref(), Some("Love Song"));
}

fn a_song_selected_in_a_set_is_copied() {
    let (mut ui, friday) = ui_with_friday("copy-in-set");
    let love_song = ui.song("Love Song");
    ui.act(|state| state.open_area(Area::Set(friday)));
    ui.act(|state| state.add_or_remove_song(love_song));
    ui.click(row("set-song", love_song));

    ui.press("cmd-c");

    assert_eq!(ui.clipboard_text().as_deref(), Some("Love Song"));
}

fn text_copied_since_adds_nothing() {
    let (mut ui, friday) = ui_with_friday("paste-text");
    let love_song = ui.song("Love Song");
    ui.act(|state| state.select_song(love_song));
    ui.press("cmd-c");

    ui.copy_elsewhere("Love Song");
    ui.act(|state| state.open_area(Area::Set(friday)));
    ui.press("cmd-v");

    assert_eq!(songs_in(&mut ui, friday), []);
}

fn a_text_field_keeps_copy_and_paste() {
    let (mut ui, friday) = ui_with_friday("paste-field");
    let love_song = ui.song("Love Song");
    ui.act(|state| state.select_song(love_song));
    ui.press("cmd-c");
    ui.act(|state| state.open_area(Area::Set(friday)));

    ui.press("cmd-k");
    ui.press("cmd-v");
    ui.settle();

    assert_eq!(songs_in(&mut ui, friday), []);
    assert_eq!(
        ui.read(|state| state.sidebar_find().to_string()),
        "Love Song"
    );
}

fn copy_in_a_field_with_nothing_selected_leaves_the_clipboard() {
    let (mut ui, _) = ui_with_friday("copy-field");
    let love_song = ui.song("Love Song");
    ui.act(|state| state.select_song(love_song));
    ui.copy_elsewhere("something else");

    ui.press("cmd-k");
    ui.press("cmd-c");

    assert_eq!(ui.clipboard_text().as_deref(), Some("something else"));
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
        a_right_click_acts_on_that_song_and_leaves_the_selection,
        shift_f10_adds_the_selected_song_to_a_set_found_by_typing,
        the_menu_opens_on_a_tags_screen,
        the_menu_opens_in_a_set_and_beside_it,
        the_menu_opens_on_a_name_match,
        new_songs_has_no_menu,
        escape_closes_the_menu_and_the_arrows_move_through_songs_again,
        an_answer_key_pressed_in_the_menu_answers_nothing,
        the_arrows_work_after_shift_f10_twice_and_escape,
        a_song_copied_in_library_is_pasted_into_the_open_set,
        copy_in_the_menu_copies_the_song_it_is_on,
        a_song_selected_in_a_set_is_copied,
        text_copied_since_adds_nothing,
        a_text_field_keeps_copy_and_paste,
        copy_in_a_field_with_nothing_selected_leaves_the_clipboard,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}

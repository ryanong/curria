//! The keys that answer suggestions, and Undo, in the real main window. GPUI's
//! macOS platform runs only on the main thread, so these don't use the test
//! harness.

mod support;

use curria::catalog::TrackId;
use curria_gui::state::{Answer, Area, LibraryState, TagTab};
use gpui_kit::SharedString;
use support::window::Ui;
use support::{SOUND, TAG, library_suggesting, library_with_near_misses};

fn personal_suggestions(name: &str) -> Ui {
    let mut ui = Ui::on(library_suggesting(name, &["a", "b"]));
    ui.act(|state| state.open_suggestions_of(TAG.into()));
    ui
}

/// The sound tag's suggestions: "example", then a and b.
fn sound_suggestions(name: &str) -> Ui {
    let mut ui = Ui::on(library_with_near_misses(name, &["a", "b"]));
    ui.until(|state| !state.saved_sound_tags().is_empty());
    ui.act(|state| {
        state.open_area(Area::SoundTag(SOUND.into()));
        state.open_tag_tab(TagTab::Suggestions);
    });
    ui.until(LibraryState::lists_suggestions);
    ui
}

fn select(ui: &mut Ui, title: &str) -> TrackId {
    let song = ui.song(title);
    ui.act(|state| state.select_song(song));
    song
}

fn answer_of(ui: &mut Ui, song: TrackId) -> Option<Answer> {
    ui.read(|state| state.answer_in_open_tag(song))
}

fn button(name: &str, song: TrackId) -> SharedString {
    format!("{name}-{}", song.0).into()
}

// ── A sound tag ─────────────────────────────────────────────────────────

fn key_1_answers_a_sound_suggestion_and_plays_the_next() {
    let mut ui = sound_suggestions("sound-key-1");
    let a = select(&mut ui, "a");

    ui.press("1");

    ui.until_plays("b");
    assert_eq!(answer_of(&mut ui, a), Some(Answer::Yes));
}

fn key_2_does_nothing_for_a_sound_tag() {
    let mut ui = sound_suggestions("sound-key-2");
    let a = select(&mut ui, "a");

    ui.press("2");

    assert_eq!(answer_of(&mut ui, a), None);
    assert_eq!(ui.read(LibraryState::selected_id), Some(a));
}

fn a_sound_tag_has_no_partly_button() {
    let mut ui = sound_suggestions("sound-no-partly");
    let a = ui.song("a");

    assert!(ui.bounds(button("Yes", a)).is_some());
    assert!(ui.bounds(button("Partly", a)).is_none());
}

fn keys_typed_in_the_sidebars_find_box_answer_nothing() {
    let mut ui = sound_suggestions("sound-typing");
    let a = select(&mut ui, "a");
    ui.press("cmd-k");

    for key in ["1", "s", "backspace", "z"] {
        ui.press(key);
    }

    assert_eq!(answer_of(&mut ui, a), None);
    assert_eq!(ui.read(LibraryState::selected_id), Some(a));
}

fn the_details_panel_takes_the_sound_tag_off_a_song() {
    let mut ui = sound_suggestions("sound-switch");
    let a = ui.song("a");
    ui.act(|state| state.answer_suggested(a, Answer::Yes));
    ui.act(|state| state.open_tag_tab(TagTab::Songs));
    ui.until(|state| state.songs_with_open_tag() == 1);

    ui.act(|state| state.select_song(a));
    ui.until(|state| state.selected_details().is_some());

    ui.click(format!("remove-sound-{SOUND}"));
    ui.until(|state| state.songs_with_open_tag() == 0);

    ui.until(|state| state.selected_details().is_some());
    assert!(ui.bounds(format!("add-sound-{SOUND}")).is_some());
}

// ── Both kinds ──────────────────────────────────────────────────────────

fn undo_is_pressed_for_a_personal_tag() {
    let mut ui = personal_suggestions("undo-personal");
    let a = select(&mut ui, "a");
    ui.press("3");
    ui.until_plays("b");

    ui.click("undo-answer");

    assert_eq!(answer_of(&mut ui, a), None);
    assert_eq!(ui.read(LibraryState::selected_id), Some(a));
}

fn undo_is_pressed_for_a_sound_tag() {
    let mut ui = sound_suggestions("undo-sound");
    let a = select(&mut ui, "a");
    ui.press("3");
    ui.until_plays("b");

    ui.click("undo-answer");

    assert_eq!(answer_of(&mut ui, a), None);
    assert_eq!(ui.read(LibraryState::selected_id), Some(a));
}

fn the_keys_still_answer_after_pressing_undo() {
    let mut ui = personal_suggestions("undo-then-key");
    let a = select(&mut ui, "a");
    ui.press("3");
    ui.click("undo-answer");

    ui.press("2");

    assert_eq!(answer_of(&mut ui, a), Some(Answer::Partly));
}

fn s_backspace_and_z_act_on_a_personal_tags_suggestions() {
    let mut ui = personal_suggestions("personal-keys");
    let a = select(&mut ui, "a");
    ui.act(|state| state.answer_suggested(a, Answer::Yes));

    ui.press("backspace");
    let cleared = answer_of(&mut ui, a);
    ui.press("z");
    let undone = answer_of(&mut ui, a);
    ui.press("s");

    assert_eq!((cleared, undone), (None, Some(Answer::Yes)));
    ui.until_plays("b");
}

fn closest_songs_show_undo_too() {
    let mut ui = Ui::with_songs("closest-keys", &["a", "b"]);
    ui.act(|state| state.open_suggestions_of(TAG.into()));

    ui.until(LibraryState::lists_suggestions);

    assert!(ui.bounds("undo-answer").is_some());
}

fn the_songs_tab_shows_no_undo() {
    let mut ui = personal_suggestions("songs-no-keys");

    ui.act(|state| state.open_tag_tab(TagTab::Songs));

    assert!(ui.bounds("undo-answer").is_none());
}

fn backspace_in_the_set_panel_takes_the_song_out_of_the_set() {
    let mut ui = personal_suggestions("backspace-set");
    let a = ui.song("a");
    ui.until(|state| state.set_panel().set().is_some());
    let set = ui.read(|state| state.set_panel().set().unwrap().id);
    ui.act(|state| state.open_area(Area::Set(set)));
    ui.act(|state| state.add_or_remove_song(a));
    ui.click(("set-song", a.0 as u64));

    ui.press("backspace");

    assert!(ui.read(|state| state.set_order().is_empty()));
}

#[cfg(target_os = "macos")]
fn main() {
    let cases: [(&str, fn()); 12] = [
        (
            "key_1_answers_a_sound_suggestion_and_plays_the_next",
            key_1_answers_a_sound_suggestion_and_plays_the_next,
        ),
        (
            "key_2_does_nothing_for_a_sound_tag",
            key_2_does_nothing_for_a_sound_tag,
        ),
        (
            "a_sound_tag_has_no_partly_button",
            a_sound_tag_has_no_partly_button,
        ),
        (
            "keys_typed_in_the_sidebars_find_box_answer_nothing",
            keys_typed_in_the_sidebars_find_box_answer_nothing,
        ),
        (
            "the_details_panel_takes_the_sound_tag_off_a_song",
            the_details_panel_takes_the_sound_tag_off_a_song,
        ),
        (
            "undo_is_pressed_for_a_personal_tag",
            undo_is_pressed_for_a_personal_tag,
        ),
        (
            "undo_is_pressed_for_a_sound_tag",
            undo_is_pressed_for_a_sound_tag,
        ),
        (
            "the_keys_still_answer_after_pressing_undo",
            the_keys_still_answer_after_pressing_undo,
        ),
        (
            "s_backspace_and_z_act_on_a_personal_tags_suggestions",
            s_backspace_and_z_act_on_a_personal_tags_suggestions,
        ),
        ("closest_songs_show_undo_too", closest_songs_show_undo_too),
        ("the_songs_tab_shows_no_undo", the_songs_tab_shows_no_undo),
        (
            "backspace_in_the_set_panel_takes_the_song_out_of_the_set",
            backspace_in_the_set_panel_takes_the_song_out_of_the_set,
        ),
    ];
    for (name, case) in cases {
        case();
        println!("{name} ... ok");
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}

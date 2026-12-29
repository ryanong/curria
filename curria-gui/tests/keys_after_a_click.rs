//! The keys mean the same after a click in a song list as before one, in the
//! real main window. GPUI's macOS platform runs only on the main thread, so
//! these don't use the test harness.

mod support;

use curria::catalog::TrackId;
use curria_gui::state::{Answer, LibraryState};
use gpui_kit::{ElementId, SharedString};
use support::window::Ui;
use support::{TAG, library_suggesting};

fn row(song: TrackId) -> ElementId {
    ("song", song.0 as u64).into()
}

fn button(name: &str, song: TrackId) -> SharedString {
    format!("{name}-{}", song.0).into()
}

fn position(ui: &mut Ui) -> f64 {
    ui.read(|state| state.player().loaded().unwrap().position_secs)
}

/// Library's songs from the top.
fn songs_from_the_top(ui: &mut Ui) -> Vec<TrackId> {
    ui.read(|state| {
        let songs = state.songs_in_open_area();
        songs.iter().map(|song| song.track.id()).collect()
    })
}

fn suggestions_of_a_and_b(name: &str) -> Ui {
    let mut ui = Ui::on(library_suggesting(name, &["a", "b"]));
    ui.act(|state| state.open_suggestions_of(TAG.into()));
    ui
}

// ── After clicking a row ────────────────────────────────────────────────

fn right_after_clicking_a_row_jumps_forward() {
    let mut ui = Ui::with_songs("row-right", &["a", "b"]);
    let b = ui.song("b");
    ui.play("a");
    ui.click(row(b));

    ui.press("right");
    ui.settle();

    assert!(position(&mut ui) > 9.9);
}

fn left_after_clicking_a_row_jumps_back() {
    let mut ui = Ui::with_songs("row-left", &["a", "b"]);
    let (a, b) = (ui.song("a"), ui.song("b"));
    ui.act(|state| state.play(a, 0.5, state.shown_order()));
    ui.until_plays("a");
    let before = position(&mut ui);
    ui.click(row(b));

    ui.press("left");
    ui.settle();

    assert!(position(&mut ui) < before - 9.0);
}

fn down_after_clicking_a_row_selects_the_next_song() {
    let mut ui = Ui::with_songs("row-down", &["a", "b"]);
    let songs = songs_from_the_top(&mut ui);
    ui.click(row(songs[0]));

    ui.press("down");

    assert_eq!(ui.read(LibraryState::selected_id), Some(songs[1]));
}

fn up_after_clicking_a_row_selects_the_song_before() {
    let mut ui = Ui::with_songs("row-up", &["a", "b"]);
    let songs = songs_from_the_top(&mut ui);
    ui.click(row(songs[1]));

    ui.press("up");

    assert_eq!(ui.read(LibraryState::selected_id), Some(songs[0]));
}

fn right_in_a_menu_opened_after_clicking_a_row_does_not_jump() {
    let mut ui = Ui::with_songs("row-menu", &["a", "b"]);
    let b = ui.song("b");
    ui.play("a");
    ui.click(row(b));

    ui.right_click(row(b));
    ui.until(LibraryState::knows_where_to_add);
    ui.press("up");
    ui.press("up");
    ui.press("right");
    ui.type_words("My");
    ui.press("enter");

    ui.until(|state| state.set_entries().iter().any(|set| set.song_count == 1));
    assert!(position(&mut ui) < 1.0);
}

// ── After clicking a button ─────────────────────────────────────────────

fn return_after_a_play_button_plays_the_selected_song() {
    let mut ui = Ui::with_songs("button-return", &["a", "b"]);
    let songs = songs_from_the_top(&mut ui);
    ui.act(|state| state.select_song(songs[0]));
    ui.click(button("play", songs[0]));
    ui.until(|state| state.player().has_loaded(songs[0]) && state.player().is_playing());
    ui.press("down");

    ui.press("enter");

    ui.until(|state| state.player().has_loaded(songs[1]) && state.player().is_playing());
}

fn return_on_the_playing_song_plays_it_from_the_start() {
    let mut ui = Ui::with_songs("button-return-same", &["a"]);
    let a = ui.song("a");
    ui.act(|state| state.select_song(a));
    ui.click(button("play", a));
    ui.until_plays("a");
    ui.press("right");
    ui.settle();

    ui.press("enter");
    ui.settle();

    assert!(ui.read(|state| state.player().is_playing()));
    assert!(position(&mut ui) < 1.0);
}

fn space_after_a_play_button_pauses_the_song_playing() {
    let mut ui = Ui::with_songs("button-space", &["a", "b"]);
    let a = ui.song("a");
    ui.click(button("play", a));
    ui.until_plays("a");
    ui.play("b");
    let b = ui.song("b");

    ui.press("space");

    ui.until(|state| state.player().has_loaded(b) && !state.player().is_playing());
}

fn return_after_a_play_button_in_suggestions_plays_the_selected_song() {
    let mut ui = suggestions_of_a_and_b("suggested-return");
    let (a, b) = (ui.song("a"), ui.song("b"));
    ui.click(button("play", a));
    ui.until_plays("a");
    ui.act(|state| state.select_song(b));

    ui.press("enter");

    ui.until_plays("b");
}

fn space_after_a_play_button_in_suggestions_pauses_the_song_playing() {
    let mut ui = suggestions_of_a_and_b("suggested-space");
    let (a, b) = (ui.song("a"), ui.song("b"));
    ui.click(button("play", a));
    ui.until_plays("a");
    ui.act(|state| state.play(b, 0.0, state.shown_order()));
    ui.until_plays("b");

    ui.press("space");

    ui.until(|state| state.player().has_loaded(b) && !state.player().is_playing());
}

fn return_after_a_clicked_answer_does_not_answer_again() {
    let mut ui = suggestions_of_a_and_b("suggested-answer");
    let (a, b) = (ui.song("a"), ui.song("b"));
    ui.click(button("Yes", a));
    ui.act(|state| {
        state.answer_suggested(a, Answer::No);
        state.select_song(b);
    });

    ui.press("enter");

    ui.until_plays("b");
    let answer = ui.read(|state| state.answer_in_open_tag(a));
    assert_eq!(answer, Some(Answer::No));
}

#[cfg(target_os = "macos")]
fn main() {
    let cases: [(&str, fn()); 11] = [
        (
            "right_after_clicking_a_row_jumps_forward",
            right_after_clicking_a_row_jumps_forward,
        ),
        (
            "left_after_clicking_a_row_jumps_back",
            left_after_clicking_a_row_jumps_back,
        ),
        (
            "down_after_clicking_a_row_selects_the_next_song",
            down_after_clicking_a_row_selects_the_next_song,
        ),
        (
            "up_after_clicking_a_row_selects_the_song_before",
            up_after_clicking_a_row_selects_the_song_before,
        ),
        (
            "right_in_a_menu_opened_after_clicking_a_row_does_not_jump",
            right_in_a_menu_opened_after_clicking_a_row_does_not_jump,
        ),
        (
            "return_after_a_play_button_plays_the_selected_song",
            return_after_a_play_button_plays_the_selected_song,
        ),
        (
            "return_on_the_playing_song_plays_it_from_the_start",
            return_on_the_playing_song_plays_it_from_the_start,
        ),
        (
            "space_after_a_play_button_pauses_the_song_playing",
            space_after_a_play_button_pauses_the_song_playing,
        ),
        (
            "return_after_a_play_button_in_suggestions_plays_the_selected_song",
            return_after_a_play_button_in_suggestions_plays_the_selected_song,
        ),
        (
            "space_after_a_play_button_in_suggestions_pauses_the_song_playing",
            space_after_a_play_button_in_suggestions_pauses_the_song_playing,
        ),
        (
            "return_after_a_clicked_answer_does_not_answer_again",
            return_after_a_clicked_answer_does_not_answer_again,
        ),
    ];
    for (name, case) in cases {
        case();
        println!("{name} ... ok");
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}

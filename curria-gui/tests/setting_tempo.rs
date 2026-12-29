//! Setting a song's tempo in the details panel of the real main window.
//! GPUI's macOS platform runs only on the main thread, so these don't use the
//! test harness.

mod support;

use std::time::Duration;

use curria_gui::state::{Answer, Area, LibraryState};
use support::window::Ui;
use support::{TAG, library_suggesting};

const FIELD_IS_OPEN: &str = "tap-tempo";

/// Library with song "a" selected and its tempo being set.
fn setting_tempo_of_a(name: &str) -> Ui {
    let mut ui = Ui::with_songs(name, &["a", "b"]);
    let a = ui.song("a");
    ui.act(|state| state.select_song(a));
    ui.click("set-tempo");
    ui
}

fn shown_bpm(ui: &mut Ui, title: &str) -> Option<f64> {
    let song = ui.song(title);
    ui.read(|state| {
        let song = state.tracks().find(song).unwrap();
        song.tempo.map(|tempo| tempo.bpm)
    })
}

fn set_a_to_71(ui: &mut Ui) {
    let a = ui.song("a");
    ui.type_words("71");
    ui.press("enter");
    ui.until(|state| state.tracks().find(a).unwrap().tempo.is_some());
}

fn is_open(ui: &mut Ui) -> bool {
    ui.bounds(FIELD_IS_OPEN).is_some()
}

fn typing_a_tempo_and_return_sets_it() {
    let mut ui = setting_tempo_of_a("tempo-type");

    set_a_to_71(&mut ui);

    assert_eq!(shown_bpm(&mut ui, "a"), Some(71.0));
    assert!(!is_open(&mut ui));
}

fn typing_replaces_the_tempo_shown() {
    let mut ui = setting_tempo_of_a("tempo-replace");
    set_a_to_71(&mut ui);
    let a = ui.song("a");

    ui.click("set-tempo");
    ui.type_words("90");
    ui.press("enter");

    ui.until(|state| state.tracks().find(a).unwrap().tempo.unwrap().bpm == 90.0);
}

fn a_number_out_of_range_is_not_saved_and_the_field_stays() {
    let mut ui = setting_tempo_of_a("tempo-range");

    ui.type_words("7");
    ui.press("enter");
    ui.settle();

    assert_eq!(shown_bpm(&mut ui, "a"), None);
    assert!(is_open(&mut ui));
}

fn tapping_t_fills_the_field_and_saves_only_on_return() {
    let mut ui = setting_tempo_of_a("tempo-tap");
    for _ in 0..4 {
        ui.press("t");
        std::thread::sleep(Duration::from_millis(300));
    }
    ui.settle();
    assert_eq!(shown_bpm(&mut ui, "a"), None);

    let a = ui.song("a");
    ui.press("enter");

    ui.until(|state| state.tracks().find(a).unwrap().tempo.is_some());
    let bpm = shown_bpm(&mut ui, "a").unwrap();
    assert!((100.0..=200.0).contains(&bpm), "{bpm}");
}

fn three_taps_leave_the_field_as_it_was() {
    let mut ui = setting_tempo_of_a("tempo-three-taps");
    ui.type_words("71");

    for _ in 0..3 {
        ui.press("t");
    }
    ui.press("enter");

    let a = ui.song("a");
    ui.until(|state| state.tracks().find(a).unwrap().tempo.is_some());
    assert_eq!(shown_bpm(&mut ui, "a"), Some(71.0));
}

fn return_saves_after_clicking_tap() {
    let mut ui = setting_tempo_of_a("tempo-click-tap");
    ui.type_words("71");

    ui.click("tap-tempo");
    ui.press("enter");

    let a = ui.song("a");
    ui.until(|state| state.tracks().find(a).unwrap().tempo.is_some());
    assert_eq!(shown_bpm(&mut ui, "a"), Some(71.0));
}

fn tapping_leaves_the_song_playing_where_it_is() {
    let mut ui = setting_tempo_of_a("tempo-tap-playing");
    ui.play("a");

    for _ in 0..4 {
        ui.press("t");
    }
    ui.settle();

    let (is_playing, position) = ui.read(|state| {
        let player = state.player();
        (player.is_playing(), player.loaded().unwrap().position_secs)
    });
    assert!(is_playing);
    assert!(position < 1.0, "{position}");
}

fn escape_leaves_the_tempo_and_keeps_the_song_selected() {
    let mut ui = setting_tempo_of_a("tempo-escape");
    let a = ui.song("a");
    ui.type_words("71");

    ui.press("escape");
    ui.settle();

    assert_eq!(shown_bpm(&mut ui, "a"), None);
    assert!(!is_open(&mut ui));
    assert_eq!(ui.read(LibraryState::selected_id), Some(a));
}

fn selecting_another_song_saves_nothing() {
    let mut ui = setting_tempo_of_a("tempo-other-song");
    let b = ui.song("b");
    ui.type_words("71");

    ui.act(|state| state.select_song(b));
    ui.settle();

    assert!(!is_open(&mut ui));
    assert_eq!(shown_bpm(&mut ui, "a"), None);
    assert_eq!(shown_bpm(&mut ui, "b"), None);
}

fn the_app_wide_keys_work_again_after_saving() {
    let mut ui = setting_tempo_of_a("tempo-keys-back");
    ui.play("a");
    set_a_to_71(&mut ui);

    ui.press("space");

    ui.until(|state| !state.player().is_playing());
}

fn use_original_takes_the_tempo_back_and_is_gone() {
    let mut ui = setting_tempo_of_a("tempo-original");
    set_a_to_71(&mut ui);
    let a = ui.song("a");

    ui.click("use-original-tempo");

    ui.until(|state| state.tracks().find(a).unwrap().tempo.is_none());
    assert!(ui.bounds("use-original-tempo").is_none());
}

fn in_new_songs_the_keys_go_to_the_tempo_and_answer_nothing() {
    let mut ui = Ui::on(library_suggesting("tempo-new-songs", &["a"]));
    let a = ui.song("a");
    ui.act(|state| state.open_area(Area::NewSongs));
    ui.until(|state| state.new_songs().open().is_some());
    ui.click("set-tempo");

    ui.type_words("1");
    ui.settle();
    ui.type_words("20");
    ui.press("enter");

    ui.until(|state| state.tracks().find(a).unwrap().tempo.is_some());
    assert_eq!(shown_bpm(&mut ui, "a"), Some(120.0));
    let answer = ui.read(|state| state.new_songs().open().unwrap().answer_for(TAG));
    assert_eq!(answer, Answer::Yes);
    assert_eq!(ui.read(|state| state.new_songs().waiting()), 1);
}

fn the_new_songs_list_shows_the_open_songs_new_tempo() {
    let mut ui = Ui::on(library_suggesting("tempo-new-songs-list", &["a"]));
    ui.act(|state| state.open_area(Area::NewSongs));
    ui.until(|state| state.new_songs().open().is_some());
    ui.click("set-tempo");

    ui.type_words("120");
    ui.press("enter");

    ui.until(|state| {
        let listed = state.new_songs().songs()[0].listed();
        listed.tempo.is_some_and(|tempo| tempo.bpm == 120.0)
    });
}

#[cfg(target_os = "macos")]
fn main() {
    let cases: [(&str, fn()); 13] = [
        (
            "typing_a_tempo_and_return_sets_it",
            typing_a_tempo_and_return_sets_it,
        ),
        (
            "typing_replaces_the_tempo_shown",
            typing_replaces_the_tempo_shown,
        ),
        (
            "a_number_out_of_range_is_not_saved_and_the_field_stays",
            a_number_out_of_range_is_not_saved_and_the_field_stays,
        ),
        (
            "tapping_t_fills_the_field_and_saves_only_on_return",
            tapping_t_fills_the_field_and_saves_only_on_return,
        ),
        (
            "three_taps_leave_the_field_as_it_was",
            three_taps_leave_the_field_as_it_was,
        ),
        (
            "return_saves_after_clicking_tap",
            return_saves_after_clicking_tap,
        ),
        (
            "tapping_leaves_the_song_playing_where_it_is",
            tapping_leaves_the_song_playing_where_it_is,
        ),
        (
            "escape_leaves_the_tempo_and_keeps_the_song_selected",
            escape_leaves_the_tempo_and_keeps_the_song_selected,
        ),
        (
            "selecting_another_song_saves_nothing",
            selecting_another_song_saves_nothing,
        ),
        (
            "the_app_wide_keys_work_again_after_saving",
            the_app_wide_keys_work_again_after_saving,
        ),
        (
            "use_original_takes_the_tempo_back_and_is_gone",
            use_original_takes_the_tempo_back_and_is_gone,
        ),
        (
            "in_new_songs_the_keys_go_to_the_tempo_and_answer_nothing",
            in_new_songs_the_keys_go_to_the_tempo_and_answer_nothing,
        ),
        (
            "the_new_songs_list_shows_the_open_songs_new_tempo",
            the_new_songs_list_shows_the_open_songs_new_tempo,
        ),
    ];
    for (name, case) in cases {
        case();
        println!("{name} ... ok");
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}

//! The outputs, the volume and the time in the player bar, in the real main
//! window. GPUI's macOS platform runs only on the main thread, so these don't
//! use the test harness.

mod support;

use std::path::PathBuf;

use curria::infra::config;
use curria_gui::playback::PlaybackEvent;
use curria_gui::state::Area;
use curria_gui::workers::Event;
use support::library_suggesting;
use support::window::Ui;

/// A window playing "a", with its settings in a config file of its own.
fn playing(name: &str) -> (Ui, PathBuf) {
    let file = std::env::temp_dir()
        .join(format!("curria-player-{name}-{}", std::process::id()))
        .join("config.toml");
    let _ = std::fs::remove_file(&file);
    let mut ui = Ui::on(library_suggesting(name, &["a", "b"]));
    ui.act(|state| state.keep_settings_in(file.clone()));
    ui.play("a");
    (ui, file)
}

fn there_are_outputs(ui: &mut Ui, names: &[&str]) {
    let names = names.iter().map(|name| name.to_string()).collect();
    ui.act(|state| state.apply(Event::Playback(PlaybackEvent::Outputs(names))));
}

/// Open the menu and let this Mac's own outputs arrive.
fn open_outputs(ui: &mut Ui) {
    ui.click("choose-output");
    ui.settle();
}

fn volume(ui: &mut Ui) -> u8 {
    ui.read(|state| state.settings().volume().percent())
}

fn time(ui: &mut Ui) -> String {
    ui.read(|state| state.player().loaded().unwrap().time_words())
}

fn an_output_chosen_in_the_player_is_chosen_in_settings() {
    let (mut ui, file) = playing("choose");
    open_outputs(&mut ui);
    there_are_outputs(&mut ui, &["Scarlett 2i2"]);

    ui.click_labelled("Scarlett 2i2");

    let chosen = ui.read(|state| {
        let choices = state.settings().output_choices();
        choices.into_iter().find(|choice| choice.is_chosen)
    });
    assert_eq!(chosen.unwrap().words(), "Scarlett 2i2");
    let saved = config::load(&file).unwrap().sound.output;
    assert_eq!(saved.as_deref(), Some("Scarlett 2i2"));
}

fn opening_the_menu_asks_for_the_outputs_again() {
    let (mut ui, _) = playing("ask-again");
    there_are_outputs(&mut ui, &["Unplugged since"]);

    open_outputs(&mut ui);

    assert!(ui.shows_labelled("System default"));
    assert!(!ui.shows_labelled("Unplugged since"));
}

fn an_output_that_arrives_while_the_menu_is_open_is_listed() {
    let (mut ui, _) = playing("arrives");
    open_outputs(&mut ui);

    there_are_outputs(&mut ui, &["Headphones"]);

    assert!(ui.shows_labelled("Headphones"));
}

fn the_menu_keeps_the_arrow_keys_on_new_songs() {
    let (mut ui, _) = playing("new-songs");
    ui.act(|state| state.open_area(Area::NewSongs));
    ui.until(|state| state.is_reviewing() && state.selected_song().is_some());
    open_outputs(&mut ui);
    there_are_outputs(&mut ui, &["Headphones"]);

    ui.press("up");
    ui.press("enter");

    let chosen = ui.read(|state| state.settings().chosen_output().map(str::to_string));
    assert_eq!(chosen.as_deref(), Some("Headphones"));
}

fn the_volume_follows_a_drag_and_is_saved_when_let_go() {
    let (mut ui, file) = playing("drag");

    ui.hold_along("volume", 1.0, 0.5);
    assert_eq!(volume(&mut ui), 50);
    assert_eq!(config::load(&file).unwrap().sound.volume.percent(), 100);
    ui.let_go();

    assert_eq!(config::load(&file).unwrap().sound.volume.percent(), 50);
}

fn right_after_dragging_the_volume_jumps_in_the_song() {
    let (mut ui, _) = playing("drag-right");
    ui.hold_along("volume", 1.0, 0.5);
    ui.let_go();

    ui.press("right");
    ui.settle();

    assert_eq!(time(&mut ui), "0:10");
    assert_eq!(volume(&mut ui), 50);
}

fn home_after_dragging_the_volume_leaves_it_alone() {
    let (mut ui, _) = playing("drag-home");
    ui.hold_along("volume", 1.0, 0.5);
    ui.let_go();

    ui.press("home");

    assert_eq!(volume(&mut ui), 50);
}

#[cfg(target_os = "macos")]
fn main() {
    let cases: [(&str, fn()); 7] = [
        (
            "an_output_chosen_in_the_player_is_chosen_in_settings",
            an_output_chosen_in_the_player_is_chosen_in_settings,
        ),
        (
            "opening_the_menu_asks_for_the_outputs_again",
            opening_the_menu_asks_for_the_outputs_again,
        ),
        (
            "an_output_that_arrives_while_the_menu_is_open_is_listed",
            an_output_that_arrives_while_the_menu_is_open_is_listed,
        ),
        (
            "the_menu_keeps_the_arrow_keys_on_new_songs",
            the_menu_keeps_the_arrow_keys_on_new_songs,
        ),
        (
            "the_volume_follows_a_drag_and_is_saved_when_let_go",
            the_volume_follows_a_drag_and_is_saved_when_let_go,
        ),
        (
            "right_after_dragging_the_volume_jumps_in_the_song",
            right_after_dragging_the_volume_jumps_in_the_song,
        ),
        (
            "home_after_dragging_the_volume_leaves_it_alone",
            home_after_dragging_the_volume_leaves_it_alone,
        ),
    ];
    for (name, case) in cases {
        case();
        println!("{name} ... ok");
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}

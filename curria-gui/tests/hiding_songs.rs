//! Hiding a song from its menu and showing it again, in the real main window.
//! GPUI's macOS platform runs only on the main thread, so these don't use the
//! test harness.

mod support;

use curria::catalog::TrackId;
use curria::sets::Place;
use curria_gui::state::{Area, LibraryState};
use gpui_kit::{ElementId, px};
use support::window::Ui;
use support::{library_of, open};

/// The songs "example", "Ke Ahi" and "Love Song".
fn ui(name: &str) -> Ui {
    Ui::with_songs(name, &["Ke Ahi", "Love Song"])
}

/// The same songs, with "Ke Ahi" and "Love Song" hidden, the latter latest.
fn ui_with_two_hidden(name: &str) -> Ui {
    let path = library_of(name, &["Ke Ahi", "Love Song"]);
    let library = open(&path);
    for song in ["Ke Ahi", "Love Song"] {
        let path = support::path_of(song);
        let song = library.catalog().track_id_at(&path).unwrap().unwrap();
        library.catalog().hide(song).unwrap();
        // The next one is hidden later, to the millisecond.
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let mut ui = Ui::on(path);
    ui.act(|state| state.open_area(Area::Settings));
    ui
}

fn row(list: &'static str, song: TrackId) -> ElementId {
    (list, song.0 as u64).into()
}

fn choose_last_in_menu(ui: &mut Ui, row: ElementId) {
    ui.right_click(row);
    ui.press("up");
    ui.press("enter");
}

fn hide(ui: &mut Ui, song: TrackId) {
    choose_last_in_menu(ui, row("song", song));
    ui.until(|state| state.is_hidden(song));
}

fn listed(ui: &mut Ui) -> Vec<TrackId> {
    ui.read(|state| state.shown_order().to_vec())
}

fn id_of(ui: &mut Ui, title: &str) -> TrackId {
    ui.read(|state| {
        let songs = state.tracks().with_hidden().iter();
        let mut named = songs.filter(|song| song.track.display_title() == title);
        named.next().expect("no such song").track.id()
    })
}

fn show_again_button(song: TrackId) -> ElementId {
    ElementId::Name(format!("show-again-{}", song.0).into())
}

// ── The song's menu ─────────────────────────────────────────────────────

fn hide_song_hides_the_song_clicked_and_keeps_the_selection() {
    let mut ui = ui("hide-clicked");
    let (example, ke_ahi, love_song) =
        (ui.song("example"), ui.song("Ke Ahi"), ui.song("Love Song"));
    ui.act(|state| state.select_song(ke_ahi));

    hide(&mut ui, love_song);

    assert_eq!(listed(&mut ui), [example, ke_ahi]);
    assert_eq!(ui.read(LibraryState::selected_id), Some(ke_ahi));
}

fn undo_brings_a_hidden_song_back() {
    let mut ui = ui("hide-undo");
    let love_song = ui.song("Love Song");
    hide(&mut ui, love_song);

    ui.wait(std::time::Duration::from_millis(500));
    ui.click("undo");

    ui.until(|state| !state.is_hidden(love_song));
    assert!(listed(&mut ui).contains(&love_song));
}

fn a_song_that_is_playing_plays_on_when_hidden() {
    let mut ui = ui("hide-playing");
    let love_song = ui.song("Love Song");
    ui.play("Love Song");

    hide(&mut ui, love_song);
    ui.settle();

    assert!(ui.read(|state| state.player().has_loaded(love_song)));
    assert!(ui.read(|state| state.player().is_playing()));
}

fn show_again_in_a_set_shows_the_hidden_song() {
    let path = library_of("hide-in-set", &["Love Song"]);
    let library = open(&path);
    let song_path = support::path_of("Love Song");
    let love_song = library.catalog().track_id_at(&song_path).unwrap().unwrap();
    let mut friday = library.create_set("Friday", None).unwrap();
    friday.place(love_song, Place::new(0, 0)).unwrap();
    library.save_set(&friday).unwrap();
    library.catalog().hide(love_song).unwrap();
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_panel().set().is_some());
    ui.act(|state| state.open_area(Area::Set(friday.id)));

    choose_last_in_menu(&mut ui, row("set-song", love_song));

    ui.until(|state| !state.is_hidden(love_song));
    assert!(ui.read(|state| state.set_panel().set().unwrap().contains(love_song)));
}

// ── Hidden songs, from Settings ─────────────────────────────────────────

fn settings_says_how_many_are_hidden_and_opens_them() {
    let mut ui = ui_with_two_hidden("hidden-open");
    ui.until(|state| state.settings().facts().is_some());
    assert_eq!(
        ui.label("view-hidden-songs").as_deref(),
        Some("View hidden songs · 2")
    );

    ui.scroll_down("settings", px(770.));
    ui.click("view-hidden-songs");

    let (ke_ahi, love_song) = (id_of(&mut ui, "Ke Ahi"), id_of(&mut ui, "Love Song"));
    let first = ui.bounds(show_again_button(love_song)).expect("not listed");
    let second = ui.bounds(show_again_button(ke_ahi)).expect("not listed");
    assert_eq!(ui.area(), Area::HiddenSongs);
    assert!(first.top() < second.top());
}

fn show_again_takes_a_song_off_the_hidden_songs() {
    let mut ui = ui_with_two_hidden("hidden-show");
    let love_song = id_of(&mut ui, "Love Song");
    ui.act(|state| state.open_area(Area::HiddenSongs));

    ui.click(show_again_button(love_song));

    ui.until(|state| !state.is_hidden(love_song));
    assert!(ui.bounds(show_again_button(love_song)).is_none());
    assert!(listed(&mut ui).contains(&love_song));
}

fn a_hidden_song_plays_from_the_hidden_songs() {
    let mut ui = ui_with_two_hidden("hidden-play");
    let love_song = id_of(&mut ui, "Love Song");
    ui.act(|state| state.open_area(Area::HiddenSongs));

    ui.click(ElementId::Name(format!("play-{}", love_song.0).into()));

    ui.until(|state| state.player().has_loaded(love_song) && state.player().is_playing());
}

fn with_none_hidden_the_screen_says_so() {
    let mut ui = ui("hidden-none");

    ui.act(|state| state.open_area(Area::HiddenSongs));

    assert!(ui.bounds("no-hidden-songs").is_some());
}

fn the_hidden_songs_lead_back_to_settings() {
    let mut ui = ui_with_two_hidden("hidden-back");
    ui.act(|state| state.open_area(Area::HiddenSongs));

    ui.click("back-to-settings");

    assert_eq!(ui.area(), Area::Settings);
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
        hide_song_hides_the_song_clicked_and_keeps_the_selection,
        undo_brings_a_hidden_song_back,
        a_song_that_is_playing_plays_on_when_hidden,
        show_again_in_a_set_shows_the_hidden_song,
        settings_says_how_many_are_hidden_and_opens_them,
        show_again_takes_a_song_off_the_hidden_songs,
        a_hidden_song_plays_from_the_hidden_songs,
        with_none_hidden_the_screen_says_so,
        the_hidden_songs_lead_back_to_settings,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}

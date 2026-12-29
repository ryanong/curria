//! The Personal tags overview, a tag's own page and its menu in the sidebar,
//! on the real main window. GPUI's macOS platform runs only on the main
//! thread, so these don't use the test harness.

mod support;

use std::path::{Path, PathBuf};

use curria::catalog::Fit;
use curria_gui::state::{Area, LibraryState, TagChange, TagTab};
use gpui_kit::SharedString;
use support::window::Ui;
use support::{TAG, library_of, library_with_yes, open, path_of};

const OTHER_TAG: &str = "CHAOS";

/// A library where the song "a" has CHAOS and the example has LYRICAL.
fn library_with_two_tags(name: &str) -> PathBuf {
    let path = library_of(name, &["a", "b"]);
    rate(&path, "a", OTHER_TAG, 5);
    path
}

fn ui_with_two_tags(name: &str) -> Ui {
    let mut ui = Ui::on(library_with_two_tags(name));
    ui.until(|state| state.tag_colours().names().len() == 2);
    ui
}

fn rate(path: &Path, song: &str, tag: &str, fit: u8) {
    let library = open(path);
    let track = library
        .catalog()
        .track_id_at(&path_of(song))
        .unwrap()
        .unwrap();
    library
        .labels()
        .assign(track, tag, Fit::new(fit).unwrap())
        .unwrap();
}

/// Enough Yes songs for curria to check itself on LYRICAL.
fn ui_with_a_tag_to_answer(name: &str) -> Ui {
    let songs: Vec<String> = (0..50).map(|nth| format!("song {nth}")).collect();
    let songs: Vec<&str> = songs.iter().map(String::as_str).collect();
    let path = library_with_yes(name, &songs);
    rate(&path, "song 0", OTHER_TAG, 5);
    let mut ui = Ui::on(path);
    ui.until(|state| state.tag_colours().names().len() == 2);
    ui
}

fn tag_line(tag: &str) -> SharedString {
    format!("tag-row-{tag}").into()
}

fn next_step(tag: &str) -> SharedString {
    format!("next-{tag}").into()
}

fn sidebar_row(tag: &str) -> SharedString {
    format!("sidebar-{:?}", personal_tag(tag)).into()
}

fn personal_tag(tag: &str) -> Area {
    Area::PersonalTag(tag.into())
}

fn tag_change(ui: &mut Ui) -> TagChange {
    ui.read(|state| state.tag_change().clone())
}

// ── The overview ────────────────────────────────────────────────────────

fn a_line_says_the_tags_songs_and_how_well_it_is_known() {
    let mut ui = ui_with_two_tags("line-words");

    ui.act(|state| state.open_area(Area::Tags));

    assert_eq!(
        ui.label(tag_line(OTHER_TAG)).as_deref(),
        Some("CHAOS, 1 song, Just started · 1 of 50 songs")
    );
}

fn a_line_opens_the_tag_on_its_songs() {
    let mut ui = ui_with_two_tags("line-opens");
    ui.act(|state| state.open_area(Area::Tags));

    ui.click(tag_line(OTHER_TAG));

    assert_eq!(ui.area(), personal_tag(OTHER_TAG));
    assert_eq!(ui.read(LibraryState::tag_tab), TagTab::Songs);
}

fn down_after_a_line_is_clicked_selects_the_tags_first_song() {
    let mut ui = ui_with_two_tags("line-keys");
    let a = ui.song("a");
    ui.act(|state| state.open_area(Area::Tags));
    ui.click(tag_line(OTHER_TAG));

    ui.press("down");

    assert_eq!(ui.read(LibraryState::selected_id), Some(a));
}

fn return_on_a_line_reached_with_tab_opens_the_tag() {
    let mut ui = ui_with_two_tags("line-return");
    ui.act(|state| state.open_area(Area::Tags));
    ui.press("cmd-k");
    ui.type_words("no such name");
    // Library, New songs, Sources, Settings, Create a tag, then the first line.
    for _ in 0..6 {
        ui.press("tab");
    }

    ui.press("enter");

    assert_eq!(ui.area(), personal_tag(TAG));
}

fn answer_songs_opens_the_tags_suggestions() {
    let mut ui = ui_with_a_tag_to_answer("step-answer");
    ui.act(|state| state.open_area(Area::Tags));

    ui.click(next_step(TAG));

    assert_eq!(ui.area(), personal_tag(TAG));
    assert_eq!(ui.read(LibraryState::tag_tab), TagTab::Suggestions);
}

fn keep_teaching_teaches_the_tag_without_opening_its_songs() {
    let mut ui = ui_with_two_tags("step-teach");
    ui.act(|state| state.open_area(Area::Tags));

    ui.click(next_step(OTHER_TAG));

    assert_eq!(ui.area(), Area::Tags);
    assert_eq!(
        ui.read(|state| state.tag_draft().unwrap().tag().to_string()),
        OTHER_TAG
    );
}

fn ignored_genres_are_folded_until_opened_and_can_be_un_ignored() {
    let path = library_of("ignored", &["a"]);
    let library = open(&path);
    let track = library
        .catalog()
        .track_id_at(&path_of("a"))
        .unwrap()
        .unwrap();
    library.catalog().set_genre(track, "Tribal").unwrap();
    library.ignored_genres().ignore("Tribal").unwrap();
    let mut ui = Ui::on(path);
    ui.until(|state| !state.ignored_genres().is_empty());
    ui.act(|state| state.open_area(Area::Tags));
    assert!(ui.bounds(("unignore-genre", 0usize)).is_none());

    ui.click("ignored-genres");
    ui.click(("unignore-genre", 0usize));

    ui.until(|state| state.ignored_genres().is_empty());
}

// ── A tag's page ────────────────────────────────────────────────────────

fn a_tags_page_says_its_answers_and_test_results() {
    let path = library_with_two_tags("page-answers");
    rate(&path, "b", OTHER_TAG, 1);
    let mut ui = Ui::on(path);
    ui.until(|state| state.tag_colours().names().len() == 2);

    ui.act(|state| state.open_area(personal_tag(OTHER_TAG)));

    assert_eq!(
        ui.label("tag-standing").as_deref(),
        Some(
            "Just started. Yes 1 · Partly 0 · No 1. \
             Curria can check itself on this tag from about 50 songs."
        )
    );
}

fn a_tag_no_playlist_teaches_names_none() {
    let mut ui = ui_with_two_tags("page-no-playlist");

    ui.act(|state| state.open_area(personal_tag(OTHER_TAG)));

    assert!(ui.bounds("tag-standing").is_some());
    assert!(ui.bounds("teaching-playlist").is_none());
}

#[cfg(feature = "playlist-files")]
fn a_tag_taught_by_a_playlist_names_it_and_manage_opens_sources() {
    let mut ui = Ui::on(library_taught_by_calm("page-playlist"));
    ui.until(|state| !state.teachers().is_empty() && state.teachers()[0].playlist.is_some());
    ui.act(|state| state.open_area(personal_tag("Calm")));
    let words = ui.label("teaching-playlist").unwrap();

    ui.click("manage-teacher");

    assert!(words.starts_with("Teaching playlist: Calm ("), "{words}");
    assert_eq!(ui.area(), Area::Sources);
}

/// A library whose home has the playlist Calm, which teaches the tag Calm.
#[cfg(feature = "playlist-files")]
fn library_taught_by_calm(name: &str) -> PathBuf {
    let path = library_of(name, &[]);
    let root = path.with_extension("home");
    std::fs::create_dir_all(root.join("Music")).unwrap();
    std::fs::create_dir_all(root.join("Playlists")).unwrap();
    std::fs::write(root.join("Music/aurora.mp3"), b"not really music").unwrap();
    std::fs::write(
        root.join("Playlists/Calm.m3u8"),
        "#EXTM3U\n../Music/aurora.mp3\n",
    )
    .unwrap();
    let library = open(&path);
    let home = curria::HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    };
    library.choose_home().run(&home).unwrap();
    library.sync().run().unwrap();
    let calm = library.list_home_playlists().run().unwrap().remove(0);
    library
        .mark_training_playlist()
        .run(&calm.id, None, None)
        .unwrap();
    library.sync().run().unwrap();
    path
}

// ── The sidebar's menu ──────────────────────────────────────────────────

fn rename_in_a_tags_menu_opens_it_with_its_name_ready_to_type_over() {
    let mut ui = ui_with_two_tags("menu-rename");
    ui.act(|state| state.open_area(personal_tag(TAG)));
    ui.right_click(sidebar_row(OTHER_TAG));

    // Rename, Delete tag.
    ui.press("down");
    ui.press("enter");
    assert_eq!(ui.area(), personal_tag(OTHER_TAG));
    ui.press("cmd-a");
    ui.type_words("STORM");
    ui.press("enter");

    ui.until(|state| state.tag_colours().names() == [TAG, "STORM"]);
}

fn delete_tag_in_a_tags_menu_waits_for_confirmation() {
    let mut ui = ui_with_two_tags("menu-delete");
    ui.right_click(sidebar_row(OTHER_TAG));

    ui.press("down");
    ui.press("down");
    ui.press("enter");
    ui.settle();

    assert_eq!(ui.area(), personal_tag(OTHER_TAG));
    assert_eq!(tag_change(&mut ui), TagChange::Deleting(OTHER_TAG.into()));
    assert_eq!(ui.read(|state| state.tag_colours().names().len()), 2);

    ui.click("confirm-delete");

    ui.until(|state| state.tag_colours().names() == [TAG]);
}

fn keep_it_leaves_the_tag() {
    let mut ui = ui_with_two_tags("menu-keep");
    ui.act(|state| state.ask_to_delete_tag(OTHER_TAG.into()));

    ui.click("keep-tag");
    ui.settle();

    assert_eq!(tag_change(&mut ui), TagChange::None);
    assert_eq!(ui.read(|state| state.tag_colours().names().len()), 2);
}

fn shift_f10_on_a_tag_opens_its_menu() {
    let mut ui = ui_with_two_tags("menu-f10");
    ui.press("cmd-k");
    ui.type_words("chaos");
    // Library, New songs, then the only result.
    ui.press("tab");
    ui.press("tab");
    ui.press("tab");

    ui.press("shift-f10");
    ui.press("down");
    ui.press("enter");

    assert_eq!(tag_change(&mut ui), TagChange::Renaming(OTHER_TAG.into()));
}

fn opening_another_tag_gives_up_a_deletion() {
    let mut ui = ui_with_two_tags("menu-give-up");
    ui.act(|state| state.ask_to_delete_tag(OTHER_TAG.into()));

    ui.click(sidebar_row(TAG));

    assert_eq!(tag_change(&mut ui), TagChange::None);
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
        a_line_says_the_tags_songs_and_how_well_it_is_known,
        a_line_opens_the_tag_on_its_songs,
        down_after_a_line_is_clicked_selects_the_tags_first_song,
        return_on_a_line_reached_with_tab_opens_the_tag,
        answer_songs_opens_the_tags_suggestions,
        keep_teaching_teaches_the_tag_without_opening_its_songs,
        ignored_genres_are_folded_until_opened_and_can_be_un_ignored,
        a_tags_page_says_its_answers_and_test_results,
        a_tag_no_playlist_teaches_names_none,
        rename_in_a_tags_menu_opens_it_with_its_name_ready_to_type_over,
        delete_tag_in_a_tags_menu_waits_for_confirmation,
        keep_it_leaves_the_tag,
        shift_f10_on_a_tag_opens_its_menu,
        opening_another_tag_gives_up_a_deletion,
    ];
    #[cfg(feature = "playlist-files")]
    run![a_tag_taught_by_a_playlist_names_it_and_manage_opens_sources];
}

#[cfg(not(target_os = "macos"))]
fn main() {}

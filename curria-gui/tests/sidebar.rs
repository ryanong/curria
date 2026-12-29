//! The sidebar's keys, clicks and drags, on the real main window. GPUI's macOS
//! platform runs only on the main thread, so these don't use the test harness.

mod support;

use std::time::Duration;

use curria::catalog::TrackId;
use curria::sets::FolderId;
use curria_gui::state::{Answer, Area, LibraryState, Shelved};
use gpui_kit::{SharedString, point, px};
use support::window::Ui;
use support::{TAG, library_of, open};

/// A window on a library with "My set" and the folder Gigs holding 2026.
fn ui_with_folders(name: &str) -> (Ui, FolderId, FolderId) {
    let path = library_of(name, &["a", "b"]);
    let library = open(&path);
    library.create_set("My set", None).unwrap();
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let year = library.set_folders().create("2026", Some(gigs)).unwrap();
    library.set_folders().expand(gigs, true).unwrap();
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_folders().len() == 2);
    (ui, gigs, year)
}

fn my_set(ui: &mut Ui) -> Shelved {
    Shelved::Set(ui.read(|state| state.set_entries()[0].id))
}

fn set_row(item: Shelved) -> SharedString {
    let Shelved::Set(set) = item else {
        panic!("a set expected");
    };
    format!("sidebar-{:?}", Area::Set(set)).into()
}

fn folder_row(folder: FolderId) -> SharedString {
    format!("sidebar-folder-{}", folder.0).into()
}

// ── The find box ────────────────────────────────────────────────────────

fn command_k_types_in_the_find_box_beside_the_same_screen() {
    let mut ui = Ui::with_songs("find-set", &["a"]);
    ui.press("cmd-5");

    ui.press("cmd-k");
    ui.type_words("my");

    assert_eq!(ui.read(|state| state.sidebar_find().to_string()), "my");
    assert_eq!(ui.area(), Area::Sources);
}

fn command_k_expands_a_collapsed_sidebar_and_types_in_its_box() {
    let mut ui = Ui::with_songs("find-collapsed", &["a"]);
    ui.act(LibraryState::collapse_or_expand_sidebar);

    ui.press("cmd-k");
    ui.type_words("my");

    assert!(!ui.read(|state| state.navigation().is_collapsed()));
    assert_eq!(ui.read(|state| state.sidebar_find().to_string()), "my");
}

fn the_collapsed_search_icon_expands_the_sidebar_and_types_in_its_box() {
    let mut ui = Ui::with_songs("find-icon", &["a"]);
    ui.act(LibraryState::collapse_or_expand_sidebar);

    ui.click("sidebar-find");
    ui.type_words("my");

    assert!(!ui.read(|state| state.navigation().is_collapsed()));
    assert_eq!(ui.read(|state| state.sidebar_find().to_string()), "my");
}

fn down_twice_then_return_opens_the_second_result() {
    let path = library_of("find-second", &["a"]);
    let library = open(&path);
    library.create_set("Friday", None).unwrap();
    let second = library.create_set("Friday night", None).unwrap().id;
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_entries().len() == 2);
    ui.press("cmd-k");
    ui.type_words("fri");

    ui.press("down");
    ui.press("down");
    ui.press("enter");

    assert_eq!(ui.area(), Area::Set(second));
    assert_eq!(ui.read(|state| state.sidebar_find().to_string()), "fri");
}

fn return_opens_the_first_result_when_none_is_marked() {
    let (mut ui, _, _) = ui_with_folders("find-first");
    let Shelved::Set(set) = my_set(&mut ui) else {
        panic!("a set expected");
    };
    ui.press("cmd-k");
    ui.type_words("my");

    ui.press("enter");

    assert_eq!(ui.area(), Area::Set(set));
}

fn choosing_a_found_folder_empties_the_box() {
    let (mut ui, gigs, _) = ui_with_folders("find-folder");
    ui.press("cmd-k");
    ui.type_words("gig");

    ui.press("enter");
    assert_eq!(ui.read(LibraryState::open_folder_id), Some(gigs));
    ui.type_words("my");

    assert_eq!(ui.read(|state| state.sidebar_find().to_string()), "my");
}

fn escape_in_the_box_clears_it_and_keeps_the_song_selected() {
    let mut ui = Ui::with_songs("find-escape", &["a"]);
    ui.press("down");
    let selected = ui.read(LibraryState::selected_id);
    ui.press("cmd-k");
    ui.type_words("fl");

    ui.press("escape");

    assert_eq!(ui.read(|state| state.sidebar_find().to_string()), "");
    assert!(selected.is_some());
    assert_eq!(ui.read(LibraryState::selected_id), selected);
}

// ── Rows and song lists ─────────────────────────────────────────────────

fn down_moves_through_songs_after_a_tag_is_clicked() {
    let mut ui = Ui::with_songs("click-then-down", &["a"]);
    let example = ui.song("example");
    ui.until(|state| !state.tag_colours().names().is_empty());
    let tag = Area::PersonalTag(support::TAG.into());
    ui.click(SharedString::from(format!("sidebar-{tag:?}")));

    ui.press("down");

    assert_eq!(ui.read(LibraryState::selected_id), Some(example));
}

fn down_on_a_focused_row_leaves_the_song_list_alone() {
    let mut ui = Ui::with_songs("row-then-down", &["a"]);
    ui.press("cmd-k");
    ui.press("tab");

    ui.press("down");

    assert_eq!(ui.read(LibraryState::selected_id), None);
}

// ── Folders ─────────────────────────────────────────────────────────────

fn a_folder_typed_beside_sets_is_listed() {
    let mut ui = Ui::with_songs("new-folder", &["a"]);

    ui.click("new-folder");
    ui.type_words("Gigs");
    ui.press("enter");

    ui.until(|state| state.set_folders().len() == 1);
    assert_eq!(ui.read(|state| state.set_folders()[0].name.clone()), "Gigs");
}

fn escape_gives_up_a_new_folder() {
    let mut ui = Ui::with_songs("no-new-folder", &["a"]);
    ui.click("new-folder");
    ui.type_words("Gigs");

    ui.press("escape");
    ui.settle();

    assert!(ui.read(|state| state.set_folders().is_empty()));
}

fn the_arrow_folds_a_folder_and_its_name_opens_it() {
    let (mut ui, gigs, _) = ui_with_folders("arrow");

    ui.click(SharedString::from(format!("expand-{}", gigs.0)));
    assert!(ui.read(|state| state.set_folders().iter().all(|folder| !folder.is_expanded)));
    assert_eq!(ui.read(LibraryState::open_folder_id), None);

    ui.click(folder_row(gigs));
    assert_eq!(ui.read(LibraryState::open_folder_id), Some(gigs));
    assert_eq!(ui.area(), Area::Library);
}

fn renaming_from_the_menu_types_over_the_name() {
    let (mut ui, gigs, _) = ui_with_folders("rename-folder");
    ui.right_click(folder_row(gigs));

    ui.press("down");
    ui.press("down");
    ui.press("enter");
    ui.press("cmd-a");
    ui.type_words("Nights");
    ui.press("enter");

    ui.until(|state| {
        state
            .set_folders()
            .iter()
            .any(|folder| folder.name == "Nights")
    });
}

// ── Moving ──────────────────────────────────────────────────────────────

fn a_set_dragged_onto_a_folder_goes_into_it() {
    let (mut ui, gigs, _) = ui_with_folders("drag-set");
    let set = my_set(&mut ui);

    ui.drag(set_row(set), folder_row(gigs));

    ui.until(|state| state.folder_around(set) == Some(gigs));
}

fn a_folder_dragged_onto_one_inside_it_stays() {
    let (mut ui, gigs, year) = ui_with_folders("drag-into-itself");

    ui.drag(folder_row(gigs), folder_row(year));
    ui.settle();

    assert_eq!(
        ui.read(|state| state.folder_around(Shelved::Folder(gigs))),
        None
    );
    assert_eq!(
        ui.read(|state| state.folder_around(Shelved::Folder(year))),
        Some(gigs)
    );
}

fn a_folder_dragged_onto_the_sets_heading_leaves_every_folder() {
    let (mut ui, _, year) = ui_with_folders("drag-out");

    ui.drag(folder_row(year), "heading-Sets");

    ui.until(|state| state.folder_around(Shelved::Folder(year)).is_none());
}

fn a_folder_dragged_onto_the_open_folders_title_moves_up_one() {
    let (mut ui, gigs, year) = ui_with_folders("drag-up");
    ui.click(folder_row(gigs));

    ui.drag(folder_row(year), "folder-title");

    ui.until(|state| state.folder_around(Shelved::Folder(year)).is_none());
}

fn shift_f10_on_a_set_moves_it_to_the_folder_chosen() {
    let (mut ui, _, year) = ui_with_folders("menu-keys");
    let set = my_set(&mut ui);
    ui.press("cmd-k");
    ui.type_words("my set");
    // Library, New songs, then the only result.
    ui.press("tab");
    ui.press("tab");
    ui.press("tab");

    ui.press("shift-f10");
    // Move to folder ▸ No folder, Gigs, Gigs / 2026.
    ui.press("down");
    ui.press("right");
    ui.press("down");
    ui.press("down");
    ui.press("enter");

    ui.until(|state| state.folder_around(set) == Some(year));
}

fn duplicate_in_a_sets_menu_opens_its_copy() {
    let (mut ui, _, _) = ui_with_folders("menu-duplicate");
    let set = my_set(&mut ui);
    ui.right_click(set_row(set));

    // Move to folder, Duplicate.
    ui.press("down");
    ui.press("down");
    ui.press("enter");

    ui.until(|state| state.set_entries().len() == 2);
    let copy = ui.read(|state| state.set_panel().set().unwrap().clone());
    assert_eq!(copy.name, "My set copy");
    assert_eq!(ui.area(), Area::Set(copy.id));
}

// ── A song carried over the sidebar ─────────────────────────────────────

/// A song listed in Library.
const FIRST_SONG: (&str, u64) = ("song", 1);

fn tag_row() -> SharedString {
    format!("sidebar-{:?}", Area::PersonalTag(TAG.into())).into()
}

/// The titles in a set, as its entry lists them.
fn titles_in(ui: &mut Ui, set: Shelved) -> Vec<String> {
    ui.read(|state| {
        let entry = state
            .set_entries()
            .iter()
            .find(|entry| Shelved::Set(entry.id) == set)
            .unwrap();
        let title = |song: &TrackId| state.tracks().find(*song).unwrap().track.display_title();
        entry.songs.iter().map(|song| title(song).into()).collect()
    })
}

fn a_song_dropped_on_a_set_joins_it_and_library_stays_open() {
    let (mut ui, _, _) = ui_with_folders("song-to-set");
    let set = my_set(&mut ui);

    ui.drag(FIRST_SONG, set_row(set));

    ui.until(|state| state.set_entries()[0].song_count == 1);
    assert_eq!(titles_in(&mut ui, set), ["example"]);
    assert_eq!(ui.area(), Area::Library);
}

fn a_song_dropped_on_a_personal_tag_is_answered_yes() {
    let mut ui = Ui::with_songs("song-to-tag", &["a"]);
    ui.until(|state| !state.tag_colours().names().is_empty());

    ui.drag(("song", 2u64), tag_row());

    ui.until(|state| state.tracks().count_with(TAG) == 2);
}

fn a_song_can_be_dropped_on_a_set_found_by_name() {
    let (mut ui, _, _) = ui_with_folders("song-to-result");
    let set = my_set(&mut ui);
    ui.press("cmd-k");
    ui.type_words("my");

    ui.drag(FIRST_SONG, set_row(set));

    ui.until(|state| state.set_entries()[0].song_count == 1);
}

fn a_song_dropped_on_library_a_folder_or_a_heading_changes_nothing() {
    let (mut ui, gigs, _) = ui_with_folders("song-nowhere");
    let set = my_set(&mut ui);

    ui.drag(FIRST_SONG, "sidebar-Library");
    ui.drag(FIRST_SONG, folder_row(gigs));
    ui.drag(FIRST_SONG, "heading-Sets");
    ui.settle();

    assert_eq!(titles_in(&mut ui, set), [""; 0]);
    assert_eq!(ui.read(|state| state.tracks().count_with(TAG)), 1);
}

fn a_song_held_over_a_closed_folder_expands_it_and_drops_on_a_set_inside() {
    let path = library_of("song-held", &["a"]);
    let library = open(&path);
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let friday = Shelved::Set(library.create_set("Friday", Some(gigs)).unwrap().id);
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_folders().len() == 1);

    ui.carry(FIRST_SONG, folder_row(gigs));
    ui.wait(Duration::from_millis(800));
    let inside = ui.bounds(set_row(friday)).expect("the folder is closed");
    ui.carry_to(inside.center());
    ui.let_go();

    ui.until(|state| state.set_entries()[0].song_count == 1);
}

fn a_song_carried_across_a_closed_folder_leaves_it_closed() {
    let path = library_of("song-across", &["a"]);
    let gigs = open(&path).set_folders().create("Gigs", None).unwrap();
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_folders().len() == 1);

    ui.carry(FIRST_SONG, folder_row(gigs));
    ui.wait(Duration::from_millis(200));
    let library = ui.bounds("sidebar-Library").unwrap();
    ui.carry_to(library.center());
    ui.wait(Duration::from_millis(800));

    assert!(!ui.read(|state| state.set_folders()[0].is_expanded));
}

fn a_song_held_near_the_bottom_scrolls_to_the_last_set() {
    let path = library_of("song-scroll", &["a"]);
    let library = open(&path);
    for nth in 1..=40 {
        library.create_set(&format!("Set {nth}"), None).unwrap();
    }
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_entries().len() == 40);
    let lists = ui.bounds("sidebar-lists").unwrap();
    let last = Shelved::Set(ui.read(|state| state.set_entries()[39].id));
    let was_in_sight = lists.contains(&ui.bounds(set_row(last)).unwrap().center());

    ui.carry(FIRST_SONG, "sidebar-Library");
    ui.carry_to(point(lists.center().x, lists.bottom() - px(10.)));
    ui.wait(Duration::from_secs(4));

    assert!(!was_in_sight);
    assert!(lists.contains(&ui.bounds(set_row(last)).unwrap().center()));
}

fn the_collapsed_sidebar_names_the_set_a_song_is_over() {
    let (mut ui, _, _) = ui_with_folders("song-collapsed");
    let set = my_set(&mut ui);
    ui.act(LibraryState::collapse_or_expand_sidebar);

    ui.carry(FIRST_SONG, set_row(set));
    let while_over = ui.bounds("song-is-over");
    ui.let_go();

    assert!(while_over.is_some());
    assert_eq!(ui.bounds("song-is-over"), None);
}

// ── The + beside Personal tags ──────────────────────────────────────────

const PLUS: &str = "New tag";

fn is_naming(ui: &mut Ui) -> bool {
    ui.bounds("accept-name").is_some()
}

fn typed_name(ui: &mut Ui, name: &str) -> bool {
    ui.press("enter");
    ui.read(|state| state.tag_draft().unwrap().tag() == name)
}

fn plus_opens_a_new_tag_from_library_ready_to_type_its_name() {
    let mut ui = Ui::with_songs("plus-library", &["a"]);

    ui.click(PLUS);
    ui.type_words("Dawn");

    assert_eq!(ui.area(), Area::Tags);
    assert!(is_naming(&mut ui));
    assert!(typed_name(&mut ui, "Dawn"));
}

fn plus_opens_a_new_tag_from_a_set() {
    let (mut ui, _, _) = ui_with_folders("plus-set");
    let set = my_set(&mut ui);
    ui.click(set_row(set));

    ui.click(PLUS);

    assert_eq!(ui.area(), Area::Tags);
    assert!(is_naming(&mut ui));
}

fn plus_opens_a_new_tag_from_the_tags_page() {
    let mut ui = Ui::with_songs("plus-tags", &["a"]);
    ui.press("cmd-3");

    ui.click(PLUS);

    assert!(is_naming(&mut ui));
}

fn plus_on_a_half_typed_tag_starts_an_empty_one() {
    let mut ui = Ui::with_songs("plus-again", &["a"]);
    ui.click(PLUS);
    ui.type_words("Dawn");

    ui.click(PLUS);
    ui.type_words("Dusk");

    assert!(typed_name(&mut ui, "Dusk"));
}

fn a_half_typed_name_survives_a_change_elsewhere() {
    let mut ui = Ui::with_songs("plus-survives", &["a"]);
    ui.click(PLUS);
    ui.type_words("Da");

    ui.act(LibraryState::refresh_tracks);
    ui.settle();
    ui.type_words("wn");

    assert!(typed_name(&mut ui, "Dawn"));
}

fn plus_while_teaching_a_tag_ends_on_an_empty_name() {
    let mut ui = Ui::with_songs("plus-teaching", &["a"]);
    let a = ui.song("a");
    ui.click(PLUS);
    ui.type_words("Dawn");
    ui.press("enter");
    ui.act(|state| state.answer_for_tag(a, Answer::Yes));

    ui.click(PLUS);
    ui.until(|state| state.tag_draft().unwrap().tag().is_empty());
    ui.type_words("Dusk");

    assert!(is_naming(&mut ui));
    assert!(typed_name(&mut ui, "Dusk"));
}

fn create_a_tag_on_the_tags_page_opens_a_new_tag() {
    let mut ui = Ui::with_songs("create-a-tag", &["a"]);
    ui.press("cmd-3");

    ui.click("new-tag");

    assert!(is_naming(&mut ui));
}

fn the_menu_bars_new_tag_opens_a_new_tag() {
    let mut ui = Ui::with_songs("menu-bar-tag", &["a"]);

    ui.press("shift-cmd-n");

    assert_eq!(ui.area(), Area::Tags);
    assert!(is_naming(&mut ui));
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
        command_k_types_in_the_find_box_beside_the_same_screen,
        command_k_expands_a_collapsed_sidebar_and_types_in_its_box,
        the_collapsed_search_icon_expands_the_sidebar_and_types_in_its_box,
        down_twice_then_return_opens_the_second_result,
        return_opens_the_first_result_when_none_is_marked,
        choosing_a_found_folder_empties_the_box,
        escape_in_the_box_clears_it_and_keeps_the_song_selected,
        down_moves_through_songs_after_a_tag_is_clicked,
        down_on_a_focused_row_leaves_the_song_list_alone,
        a_folder_typed_beside_sets_is_listed,
        escape_gives_up_a_new_folder,
        the_arrow_folds_a_folder_and_its_name_opens_it,
        renaming_from_the_menu_types_over_the_name,
        a_set_dragged_onto_a_folder_goes_into_it,
        a_folder_dragged_onto_one_inside_it_stays,
        a_folder_dragged_onto_the_sets_heading_leaves_every_folder,
        a_folder_dragged_onto_the_open_folders_title_moves_up_one,
        shift_f10_on_a_set_moves_it_to_the_folder_chosen,
        duplicate_in_a_sets_menu_opens_its_copy,
        a_song_dropped_on_a_set_joins_it_and_library_stays_open,
        a_song_dropped_on_a_personal_tag_is_answered_yes,
        a_song_can_be_dropped_on_a_set_found_by_name,
        a_song_dropped_on_library_a_folder_or_a_heading_changes_nothing,
        a_song_held_over_a_closed_folder_expands_it_and_drops_on_a_set_inside,
        a_song_carried_across_a_closed_folder_leaves_it_closed,
        a_song_held_near_the_bottom_scrolls_to_the_last_set,
        the_collapsed_sidebar_names_the_set_a_song_is_over,
        plus_opens_a_new_tag_from_library_ready_to_type_its_name,
        plus_opens_a_new_tag_from_a_set,
        plus_opens_a_new_tag_from_the_tags_page,
        plus_on_a_half_typed_tag_starts_an_empty_one,
        a_half_typed_name_survives_a_change_elsewhere,
        plus_while_teaching_a_tag_ends_on_an_empty_name,
        create_a_tag_on_the_tags_page_opens_a_new_tag,
        the_menu_bars_new_tag_opens_a_new_tag,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}

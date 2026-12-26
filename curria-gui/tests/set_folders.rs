//! Folders of sets in the sidebar, from what the user does to what the
//! library keeps.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::sets::{FolderId, SetId};
use curria_gui::state::{Area, LibraryState, ShelfRow, Shelved, SidebarChoice, SidebarView};
use curria_gui::workers::Event;
use support::{TAG, library_of, open, state_on};

/// The folder Gigs, holding 2026, which holds the set Friday; and the set My
/// set outside any folder.
struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
    gigs: FolderId,
    year: FolderId,
    friday: SetId,
    loose_set: SetId,
}

impl App {
    fn new(name: &str) -> Self {
        let path = library_of(name, &[]);
        let library = open(&path);
        let gigs = library.set_folders().create("Gigs", None).unwrap();
        let year = library.set_folders().create("2026", Some(gigs)).unwrap();
        let friday = library.create_set("Friday", Some(year)).unwrap().id;
        let loose_set = library.create_set("My set", None).unwrap().id;
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
            gigs,
            year,
            friday,
            loose_set,
        };
        app.state.refresh_tracks();
        app.state.open_latest_set();
        app.until(|state| {
            state.set_entries().len() == 2 && !state.tag_colours().names().is_empty()
        });
        app
    }

    fn until(&mut self, reached: impl Fn(&LibraryState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !reached(&self.state) {
            let event = self
                .events
                .recv_deadline(deadline)
                .expect("the app never got there");
            self.state.apply(event);
        }
    }

    fn until_arranged(&mut self) {
        loop {
            let event = self
                .events
                .recv_timeout(Duration::from_secs(10))
                .expect("the sets were never arranged");
            let arranged = matches!(event, Event::SetsArranged { .. });
            self.state.apply(event);
            if arranged {
                return;
            }
        }
    }

    /// The names of the sets and folders the sidebar lists.
    fn listed(&self) -> Vec<String> {
        let rows = match self.state.sidebar_view() {
            SidebarView::Everything { sets, .. } => sets,
            SidebarView::Folder { rows, .. } => rows,
            SidebarView::Results(_) => panic!("results are showing"),
        };
        rows.into_iter().map(|row: ShelfRow| row.name).collect()
    }

    fn stored_folder_of(&self, set: SetId) -> Option<FolderId> {
        open(&self.path).set_folders().folder_of(set).unwrap()
    }
}

// ── Opening and expanding ───────────────────────────────────────────────

#[test]
fn the_app_starts_on_the_whole_sidebar() {
    let app = App::new("start");

    assert_eq!(app.listed(), ["Gigs", "My set"]);
}

#[test]
fn opening_a_folder_leaves_the_open_screen() {
    let mut app = App::new("open");
    app.state.open_area(Area::Set(app.loose_set));

    app.state.open_folder(app.gigs);

    assert_eq!(app.listed(), ["2026"]);
    assert_eq!(app.state.navigation().current(), &Area::Set(app.loose_set));
}

#[test]
fn back_goes_up_one_folder_then_to_the_whole_sidebar() {
    let mut app = App::new("back");
    app.state.open_folder(app.gigs);
    app.state.open_folder(app.year);

    app.state.leave_folder();
    assert_eq!(app.listed(), ["2026"]);

    app.state.leave_folder();
    assert_eq!(app.listed(), ["Gigs", "My set"]);
}

#[test]
fn an_expanded_folder_is_still_expanded_when_the_app_is_reopened() {
    let mut app = App::new("expand");

    app.state.expand_or_fold(app.gigs);
    assert_eq!(app.listed(), ["Gigs", "2026", "My set"]);
    app.until_arranged();

    let stored = open(&app.path).set_folders().list().unwrap();
    let gigs = stored.iter().find(|folder| folder.id == app.gigs).unwrap();
    assert!(gigs.is_expanded);
    assert_eq!(app.state.navigation().current(), &Area::Library);
}

// ── Making, naming and deleting ─────────────────────────────────────────

#[test]
fn a_new_folder_is_made_in_the_folder_shown() {
    let mut app = App::new("make");
    app.state.open_folder(app.gigs);

    app.state.create_folder("2027");
    app.until_arranged();

    assert_eq!(app.listed(), ["2026", "2027"]);
}

#[test]
fn a_renamed_folder_is_listed_by_its_new_name() {
    let mut app = App::new("rename-folder");

    app.state.rename_folder(app.gigs, "Nights");
    app.until_arranged();

    assert_eq!(app.listed(), ["Nights", "My set"]);
}

#[test]
fn deleting_a_folder_keeps_its_set_in_the_folder_around_it() {
    let mut app = App::new("delete-folder");
    app.state.open_folder(app.gigs);

    app.state.delete_folder(app.year);
    app.until_arranged();

    assert_eq!(app.listed(), ["Friday"]);
    assert_eq!(app.stored_folder_of(app.friday), Some(app.gigs));
}

#[test]
fn deleting_the_folder_shown_shows_the_one_around_it() {
    let mut app = App::new("delete-shown");
    app.state.open_folder(app.year);

    app.state.delete_folder(app.year);
    app.until_arranged();

    assert_eq!(app.state.open_folder_id(), Some(app.gigs));
    assert_eq!(app.listed(), ["Friday"]);
}

#[test]
fn a_new_set_opens_in_the_folder_shown() {
    let mut app = App::new("new-set-in-folder");
    app.state.open_folder(app.gigs);

    app.state.create_set();
    app.until(|state| state.set_entries().len() == 3);

    let made = app.state.set_panel().set().unwrap().id;
    assert_eq!(app.state.navigation().current(), &Area::Set(made));
    assert_eq!(app.stored_folder_of(made), Some(app.gigs));
}

#[test]
fn a_new_set_is_outside_any_folder_when_none_is_shown() {
    let mut app = App::new("new-set-outside");

    app.state.create_set();
    app.until(|state| state.set_entries().len() == 3);

    assert_eq!(app.listed(), ["Gigs", "My set", "New set"]);
}

// ── Moving ──────────────────────────────────────────────────────────────

#[test]
fn a_set_moves_into_a_folder() {
    let mut app = App::new("move-set");

    app.state
        .move_in_sidebar(Shelved::Set(app.loose_set), Some(app.gigs));
    app.until_arranged();

    assert_eq!(app.stored_folder_of(app.loose_set), Some(app.gigs));
    assert_eq!(app.listed(), ["Gigs"]);
}

#[test]
fn a_folder_cannot_move_into_one_inside_it() {
    let app = App::new("move-refused");

    assert!(
        !app.state
            .can_move(Shelved::Folder(app.gigs), Some(app.year))
    );
    assert!(
        !app.state
            .can_move(Shelved::Folder(app.gigs), Some(app.gigs))
    );
}

#[test]
fn the_folder_an_item_is_in_is_not_a_place_to_move_it() {
    let app = App::new("move-nowhere");

    assert!(!app.state.can_move(Shelved::Set(app.friday), Some(app.year)));
    assert!(!app.state.can_move(Shelved::Set(app.loose_set), None));
}

#[test]
fn moving_up_goes_to_the_folder_around() {
    let mut app = App::new("move-up");

    app.state.move_up_one_folder(Shelved::Set(app.friday));
    app.until_arranged();

    assert_eq!(app.stored_folder_of(app.friday), Some(app.gigs));
}

#[test]
fn the_move_menu_lists_folders_by_path_but_not_the_moved_one_or_those_inside_it() {
    let app = App::new("move-targets");
    let words = |item| -> Vec<String> {
        let targets = app.state.move_targets(item);
        targets.into_iter().map(|target| target.words).collect()
    };

    assert_eq!(
        words(Shelved::Set(app.friday)),
        ["No folder", "Gigs", "Gigs / 2026"]
    );
    assert_eq!(words(Shelved::Folder(app.gigs)), ["No folder"]);
}

// ── Finding by name ─────────────────────────────────────────────────────

#[test]
fn choosing_a_found_set_opens_it_and_keeps_the_results() {
    let mut app = App::new("find-set");
    app.state.find_in_sidebar("fri".into());

    app.state.choose_marked_result();

    assert_eq!(app.state.navigation().current(), &Area::Set(app.friday));
    assert_eq!(app.state.sidebar_find(), "fri");
}

#[test]
fn choosing_a_found_tag_opens_it_and_keeps_the_results() {
    let mut app = App::new("find-tag");
    app.state.find_in_sidebar("lyr".into());

    app.state.choose_marked_result();

    assert_eq!(
        app.state.navigation().current(),
        &Area::PersonalTag(TAG.into())
    );
    assert_eq!(app.state.sidebar_find(), "lyr");
}

#[test]
fn choosing_a_found_folder_shows_it_and_empties_the_box() {
    let mut app = App::new("find-folder");
    app.state.find_in_sidebar("gig".into());

    app.state.choose_in_sidebar(SidebarChoice::Folder(app.gigs));

    assert_eq!(app.state.sidebar_find(), "");
    assert_eq!(app.listed(), ["2026"]);
}

#[test]
fn clearing_the_box_brings_back_the_folder_shown_before() {
    let mut app = App::new("find-clear");
    app.state.open_folder(app.gigs);
    app.state.find_in_sidebar("fri".into());

    app.state.clear_sidebar_find();

    assert_eq!(app.listed(), ["2026"]);
}

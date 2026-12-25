//! The Sources screen, from what the user presses to what is in their music
//! library.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use curria::catalog::TrackId;
use curria::{ExistingExamples, HomeChange, HomeLocation};
use curria_gui::state::{Area, LibraryState, Notice, StepState, TeacherChange};
use curria_gui::workers::Event;
use support::{TAG, library_of, open, state_on};

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
}

impl App {
    fn on(path: PathBuf) -> Self {
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.refresh_tracks();
        app.state.open_area(Area::Sources);
        app.until(|state| state.sources().standing().is_some());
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

    fn add_teacher(&mut self, playlist: &str, tag: Option<&str>) {
        self.state.start_adding_teacher();
        let path = playlist.to_string();
        self.until(|state| {
            state
                .playlists_to_teach_from()
                .iter()
                .any(|entry| entry.path == path)
        });
        let chosen = self
            .state
            .playlists_to_teach_from()
            .into_iter()
            .find(|entry| entry.path == playlist)
            .unwrap();
        self.state.choose_teaching_playlist(chosen);
        self.state.choose_tag_to_teach(tag.map(str::to_string));
        self.state.add_teacher();
    }
}

/// Folders that can be a home, with a playlist of one song.
fn folders(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("curria-gui-sources-{name}-{unique}"));
    std::fs::create_dir_all(root.join("Music")).unwrap();
    std::fs::create_dir_all(root.join("Playlists")).unwrap();
    std::fs::write(root.join("Music/aurora.mp3"), b"not really music").unwrap();
    std::fs::write(
        root.join("Playlists/Calm.m3u8"),
        "#EXTM3U\n../Music/aurora.mp3\n",
    )
    .unwrap();
    root
}

fn empty_library(name: &str) -> PathBuf {
    let path = folders(name).join("library.db");
    open(&path);
    path
}

/// A library whose home is `root`, already read.
fn library_at_home(name: &str, root: &Path) -> PathBuf {
    let path = library_of(name, &[]);
    let library = open(&path);
    let home = HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    };
    library.choose_home().run(&home).unwrap();
    library.sync().run().unwrap();
    path
}

fn has_error(state: &mut LibraryState) -> bool {
    state
        .take_notices()
        .iter()
        .any(|notice| matches!(notice, Notice::Error(_)))
}

#[test]
fn a_library_without_a_home_can_still_be_updated() {
    let mut app = App::on(empty_library("no-home"));
    assert!(app.state.sources().needs_home());

    app.state.update_library();
    app.until(|state| state.running_job().is_none());

    assert!(!has_error(&mut app.state));
    let steps = app.state.sources().steps(None);
    assert!(steps.iter().all(|step| step.state == StepState::Resting));
    assert_eq!(steps[0].detail, "none chosen");
}

#[test]
fn folders_become_the_home_once_both_are_picked() {
    let root = folders("choose");
    let mut app = App::on(library_of("choose-home", &[]));

    app.state.pick_music_folder(root.join("Music"));
    app.state.pick_playlist_folder(root.join("Playlists"));
    app.state.choose_folders();
    app.until(|state| !state.sources().needs_home());

    assert!(app.state.sources().home_name().is_some());
}

#[test]
fn a_home_can_be_changed_for_another() {
    let first = folders("change-from");
    let second = folders("change-to");
    let mut app = App::on(library_at_home("change-home", &first));

    app.state.start_changing_home();
    assert!(app.state.sources().is_choosing_home());
    app.state.pick_music_folder(second.join("Music"));
    app.state.pick_playlist_folder(second.join("Playlists"));
    app.state.choose_folders();
    app.until(|state| !state.sources().is_choosing_home());

    let standing = open(&app.path).standing().run().unwrap();
    assert_eq!(
        standing.home,
        Some(HomeLocation::PlaylistFiles {
            music_dir: second.join("Music"),
            playlist_dir: second.join("Playlists"),
        })
    );
}

#[test]
fn a_library_chosen_at_first_launch_is_read_straight_away() {
    let root = folders("first-launch");
    let mut app = App::on(empty_library("first-launch"));
    assert!(app.state.sources().is_first_launch());

    app.state.pick_music_folder(root.join("Music"));
    app.state.pick_playlist_folder(root.join("Playlists"));
    app.state.choose_folders();
    app.until(|state| state.running_job().is_some());
    app.until(|state| state.running_job().is_none());
    app.state.refresh_sources();
    app.until(|state| state.sources().standing().is_some_and(|s| s.songs == 1));

    assert!(!app.state.sources().is_first_launch());
}

#[test]
fn a_library_chosen_at_first_launch_is_offered_for_review_once_read() {
    let root = folders("first-review");
    let mut app = App::on(empty_library("first-review"));
    app.state.pick_music_folder(root.join("Music"));
    app.state.pick_playlist_folder(root.join("Playlists"));
    app.state.choose_folders();

    app.until(|state| state.import_review().is_some());

    let review = app.state.import_review().unwrap();
    assert_eq!(app.state.navigation().current(), &Area::ImportReview);
    assert_eq!(review.items()[0].name, "Calm");
}

#[test]
fn finishing_the_review_makes_a_set_of_a_small_playlist() {
    let root = folders("finish-review");
    let mut app = App::on(library_at_home("finish-review", &root));
    app.state.open_import_review();
    app.until(|state| state.import_review().is_some());

    app.state.finish_import_review();
    app.until(|state| state.navigation().current() == &Area::Library);

    let library = open(&app.path);
    let sets = library.sets().list().unwrap();
    assert!(sets.iter().any(|set| set.name == "Calm"));
}

#[test]
fn a_new_playlist_is_made_only_after_the_user_approves_it() {
    let root = folders("approve");
    let mut app = App::on(library_at_home("approve", &root));
    let playlist = root.join("Playlists/Warm-up.m3u8");

    queue_playlist(&mut app, "Warm-up");
    app.until(|state| !state.sources().approvals().changes().is_empty());
    assert!(!playlist.exists());

    app.state.approve_changes();
    app.until(|state| {
        state.running_job().is_none() && state.sources().approvals().changes().is_empty()
    });
    assert!(playlist.exists());
}

#[test]
fn a_discarded_change_never_reaches_the_home() {
    let root = folders("discard");
    let mut app = App::on(library_at_home("discard", &root));
    queue_playlist(&mut app, "Warm-up");
    app.until(|state| !state.sources().approvals().changes().is_empty());

    let change = app.state.sources().approvals().changes()[0].id;
    app.state.skip_changes(vec![change]);
    app.until(|state| state.sources().approvals().changes().is_empty());

    assert!(!app.state.can_approve());
    assert!(!root.join("Playlists/Warm-up.m3u8").exists());
}

#[test]
fn a_change_that_cannot_be_made_stays_with_its_reason() {
    let root = folders("problem");
    let path = library_at_home("problem", &root);
    open(&path)
        .waiting_changes()
        .queue(&HomeChange::CreatePlaylist {
            name: "Lost songs".into(),
            songs: vec![TrackId(9999)],
        })
        .unwrap();
    let mut app = App::on(path);
    app.until(|state| !state.sources().approvals().changes().is_empty());

    app.state.approve_changes();
    app.until(|state| {
        state
            .sources()
            .approvals()
            .changes()
            .iter()
            .any(|change| change.problem.is_some())
    });

    assert!(has_error(&mut app.state));
}

#[test]
fn a_playlist_teaches_a_new_tag_named_after_it() {
    let root = folders("teach-new");
    let mut app = App::on(library_at_home("teach-new", &root));

    app.add_teacher("Calm", None);
    app.until(|state| !state.teachers().is_empty());

    let teachers = app.state.teachers();
    assert_eq!(teachers[0].name(), "Calm");
    assert_eq!(app.state.sources().teacher_change(), &TeacherChange::None);
}

#[test]
fn a_new_tag_taught_by_a_playlist_is_listed_straight_away() {
    let root = folders("teach-listed");
    let mut app = App::on(library_at_home("teach-listed", &root));

    app.add_teacher("Calm", None);

    app.until(|state| state.tag_colours().names().contains(&"Calm".to_string()));
}

#[test]
fn songs_a_tag_already_has_wait_to_be_added_to_its_playlist() {
    let root = folders("teach-existing");
    let mut app = App::on(library_at_home("teach-existing", &root));

    app.add_teacher("Calm", Some(TAG));
    app.until(|state| {
        matches!(state.sources().teacher_change(), TeacherChange::Adding(new) if new.outside == Some(1))
    });
    app.state.add_teacher_and(ExistingExamples::AddWhenApproved);
    app.until(|state| !state.sources().approvals().changes().is_empty());

    assert_eq!(app.state.teachers()[0].tag, TAG);
}

#[test]
fn a_playlist_stops_teaching_once_the_user_confirms() {
    let root = folders("stop-teaching");
    let mut app = App::on(library_at_home("stop-teaching", &root));
    app.add_teacher("Calm", None);
    app.until(|state| !state.teachers().is_empty());
    let tag = app.state.teachers()[0].tag.clone();

    app.state.start_removing_teacher(tag);
    assert_eq!(app.state.teachers().len(), 1);
    app.state.remove_teacher();
    app.until(|state| state.teachers().is_empty());

    assert!(
        open(&app.path)
            .standing()
            .run()
            .unwrap()
            .training_playlists
            .is_empty()
    );
}

/// Ask for an empty playlist in the home, as sending a set does.
fn queue_playlist(app: &mut App, name: &str) {
    let change = curria::HomeChange::CreatePlaylist {
        name: name.into(),
        songs: Vec::new(),
    };
    open(&app.path).waiting_changes().queue(&change).unwrap();
    app.state.refresh_sources();
}

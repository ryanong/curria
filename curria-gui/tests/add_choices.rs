//! What the song menu's side menus list, and how each is marked.

mod support;

use std::path::Path;
use std::time::{Duration, Instant};

use curria::Library;
use curria::catalog::{Fit, TrackId};
use curria_gui::state::{AddChoice, AddTo, Answer, LibraryState};
use support::{TAG, library_of, open, path_of, state_on};

fn song_in(library: &Library, title: &str) -> TrackId {
    let id = library.catalog().track_id_at(&path_of(title)).unwrap();
    id.expect("no such song")
}

/// The app, with the menu open on `song`.
fn menu_on(song: TrackId, path: &Path) -> LibraryState {
    let (mut state, events) = state_on(path);
    state.load_library();
    let deadline = Instant::now() + Duration::from_secs(10);
    let wait_until = |state: &mut LibraryState, reached: &dyn Fn(&LibraryState) -> bool| {
        while !reached(state) {
            state.apply(events.recv_deadline(deadline).expect("never got there"));
        }
    };
    wait_until(&mut state, &|state| {
        state.set_panel().set().is_some() && !state.tracks().is_empty()
    });
    state.ask_where_to_add(song);
    wait_until(&mut state, &|state| {
        !state.add_choices(song, AddTo::Set, "").is_empty()
    });
    state
}

fn names(choices: &[AddChoice]) -> Vec<&str> {
    choices.iter().map(|choice| choice.name.as_str()).collect()
}

fn standing_of(name: &str, choices: &[AddChoice]) -> Option<Answer> {
    let choice = choices.iter().find(|choice| choice.name == name);
    choice.expect("not listed").standing
}

/// Sets named Set 1 to Set 14, changed in that order.
fn library_with_14_sets(name: &str) -> (std::path::PathBuf, TrackId) {
    let path = library_of(name, &["a"]);
    let library = open(&path);
    for nth in 1..=14 {
        library.create_set(&format!("Set {nth}"), None).unwrap();
    }
    let song = song_in(&library, "a");
    (path, song)
}

#[test]
fn with_nothing_typed_the_10_sets_changed_latest_are_listed_latest_first() {
    let (path, song) = library_with_14_sets("latest-sets");

    let state = menu_on(song, &path);

    assert_eq!(
        names(&state.add_choices(song, AddTo::Set, "")),
        [
            "Set 14", "Set 13", "Set 12", "Set 11", "Set 10", "Set 9", "Set 8", "Set 7", "Set 6",
            "Set 5"
        ]
    );
}

#[test]
fn typing_finds_a_set_that_is_not_among_the_latest() {
    let path = library_of("typed-set", &["a"]);
    let library = open(&path);
    library.create_set("Sunday Wave", None).unwrap();
    for nth in 1..=14 {
        library.create_set(&format!("Set {nth}"), None).unwrap();
    }
    let song = song_in(&library, "a");

    let state = menu_on(song, &path);

    assert_eq!(
        names(&state.add_choices(song, AddTo::Set, "sun")),
        ["Sunday Wave"]
    );
}

#[test]
fn a_set_shows_its_folders_and_whether_it_has_the_song() {
    let path = library_of("set-marks", &["a"]);
    let library = open(&path);
    let song = song_in(&library, "a");
    let gigs = library.set_folders().create("Gigs", None).unwrap();
    let year = library.set_folders().create("2026", Some(gigs)).unwrap();
    library.create_set("Saturday", None).unwrap();
    let mut friday = library.create_set("Friday", Some(year)).unwrap();
    friday.add_at_end(song);
    library.save_set(&friday).unwrap();

    let state = menu_on(song, &path);
    let sets = state.add_choices(song, AddTo::Set, "");

    assert_eq!(sets[0].folders.as_deref(), Some("Gigs / 2026"));
    assert_eq!(standing_of("Friday", &sets), Some(Answer::Yes));
    assert_eq!(standing_of("Saturday", &sets), None);
}

#[test]
fn personal_tags_show_the_songs_answer() {
    let path = library_of("tag-marks", &["a"]);
    let library = open(&path);
    library.create_set("Friday", None).unwrap();
    let song = song_in(&library, "a");
    let example = song_in(&library, "example");
    for (tag, fit) in [("Warm", 3), ("Cold", 1)] {
        let fit = Fit::new(fit).unwrap();
        library.labels().assign(song, tag, fit).unwrap();
    }
    let yes = Fit::new(5).unwrap();
    library.labels().assign(example, "Late", yes).unwrap();

    let state = menu_on(song, &path);
    let tags = state.add_choices(song, AddTo::PersonalTag, "");

    assert_eq!(standing_of("Warm", &tags), Some(Answer::Partly));
    assert_eq!(standing_of("Cold", &tags), Some(Answer::No));
    assert_eq!(standing_of("Late", &tags), None);
    assert_eq!(standing_of(TAG, &tags), None);
}

#[test]
fn sound_tags_show_whether_the_song_has_them() {
    let path = library_of("sound-marks", &["a"]);
    let library = open(&path);
    library.create_set("Friday", None).unwrap();
    let song = song_in(&library, "a");
    let sounds = library.sound_tags();
    sounds
        .cache_term_embeddings(&|_| Ok(unlike_every_song()))
        .unwrap();
    sounds.save("piano").unwrap();
    sounds.save("tribal drums").unwrap();
    sounds.switch("piano", song, true).unwrap();

    let state = menu_on(song, &path);
    let sounds = state.add_choices(song, AddTo::SoundTag, "");

    assert_eq!(standing_of("piano", &sounds), Some(Answer::Yes));
    assert_eq!(standing_of("tribal drums", &sounds), None);
}

#[test]
fn a_kind_the_user_has_none_of_lists_nothing() {
    let path = library_of("no-sounds", &["a"]);
    let library = open(&path);
    library.create_set("Friday", None).unwrap();
    let song = song_in(&library, "a");

    let state = menu_on(song, &path);

    assert!(state.add_choices(song, AddTo::SoundTag, "").is_empty());
}

fn unlike_every_song() -> Vec<f32> {
    let mut unlike = vec![0.0; 512];
    unlike[511] = 1.0;
    unlike
}

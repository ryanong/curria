//! Making, adjusting and removing a sound tag, from what the user does to what
//! the library keeps. Every description sounds like "example", so no model is
//! loaded.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::TrackMetadata;
use curria_gui::state::{Area, ImportReview, LibraryState, Notice, TagTab};
use curria_gui::workers::Event;
use support::{library_of, open, path_of, state_encoding, text_like_example};

const BOWLS: &str = "singing bowls";

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
}

impl App {
    /// "example" and four songs, less and less like any description.
    fn new(name: &str) -> Self {
        let path = library_of(name, &["a", "b", "c", "d"]);
        let (state, events) = state_encoding(&path, text_like_example);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.load_library();
        app.until(|state| !state.tracks().is_empty());
        app.state.open_area(Area::Sounds);
        app
    }

    /// The songs of "singing bowls", with two above the line.
    fn trying_bowls(name: &str) -> Self {
        let mut app = Self::new(name);
        app.describe(BOWLS);
        app.state.move_sound_line_below(2);
        app
    }

    /// The sound tag "singing bowls", which two songs have, open.
    fn with_bowls(name: &str) -> Self {
        let mut app = Self::trying_bowls(name);
        app.state.keep_sound_line();
        app.until(|state| state.songs_with_open_tag() == 2);
        app
    }

    fn adjusting_bowls(name: &str) -> Self {
        let mut app = Self::with_bowls(name);
        app.state.adjust_sound();
        app.until(LibraryState::is_adjusting_sound);
        app
    }

    /// The import review's last step, with one genre left undecided.
    fn review_sounds_of_import(&mut self) {
        let techno = TrackMetadata {
            path: path_of("techno"),
            genre: Some("Techno".into()),
            ..TrackMetadata::default()
        };
        open(&self.path).catalog().upsert_track(&techno).unwrap();
        self.state.open_import_review();
        self.until(|state| state.import_review().is_some());
        for _ in 0..2 {
            self.state.change_import_review(ImportReview::next);
        }
    }

    fn describe(&mut self, phrase: &str) {
        self.state.find_sound(phrase);
        self.until(|state| state.sound_line().is_some());
    }

    fn until(&mut self, reached: impl Fn(&LibraryState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !reached(&self.state) {
            let Ok(event) = self.events.recv_deadline(deadline) else {
                panic!("the app never got there: {:?}", self.state.take_notices());
            };
            self.state.apply(event);
        }
    }

    fn listed(&self) -> Vec<String> {
        let songs = self.state.songs_in_open_area();
        songs
            .iter()
            .map(|song| song.track.display_title().to_string())
            .collect()
    }

    fn count_beside(&self, term: &str) -> Option<usize> {
        let counts = self.state.saved_sound_tag_counts();
        counts
            .iter()
            .find(|tag| tag.term == term)
            .map(|tag| tag.songs)
    }

    fn songs_kept_with(&self, term: &str) -> usize {
        let library = open(&self.path);
        library.sound_tags().members(term).unwrap().len()
    }

    fn saved(&self) -> Vec<String> {
        open(&self.path).sound_tags().saved().unwrap()
    }
}

/// The songs of these libraries have no files to write to.
fn is_about_genres(notice: &Notice) -> bool {
    matches!(notice, Notice::Error(message) if message.starts_with("The genre of"))
}

// ── Making one ──────────────────────────────────────────────────────────

#[test]
fn a_described_sound_lists_every_song_and_tags_none() {
    let app = App::trying_bowls("sounds-describe");

    let line = app.state.sound_line().unwrap();
    assert_eq!((line.songs().len(), line.above()), (5, 2));
    assert!(app.saved().is_empty());
}

#[test]
fn keeping_the_line_tags_the_songs_above_it_and_opens_them() {
    let mut app = App::with_bowls("sounds-save");

    app.until(|state| !state.saved_sound_tag_counts().is_empty());

    assert_eq!(
        app.state.navigation().current(),
        &Area::SoundTag(BOWLS.into())
    );
    assert_eq!(app.listed(), ["example", "a"]);
    assert_eq!(app.count_beside(BOWLS), Some(2));
    assert_eq!(app.songs_kept_with(BOWLS), 2);
}

#[test]
fn leaving_without_keeping_the_line_tags_nothing() {
    let mut app = App::trying_bowls("sounds-leave");

    app.state.open_area(Area::Library);
    app.state.open_area(Area::Sounds);
    app.until(|state| state.suggested_sounds().is_some());

    assert!(app.state.sound_line().is_none());
    assert!(app.saved().is_empty());
}

#[test]
fn a_sound_described_again_in_capitals_opens_its_songs() {
    let mut app = App::with_bowls("sounds-again");
    app.state.open_area(Area::Sounds);

    app.state.find_sound("Singing Bowls");
    app.until(|state| state.navigation().is_open(&Area::SoundTag(BOWLS.into())));

    assert_eq!(app.saved(), [BOWLS]);
}

#[test]
fn a_saved_suggestion_is_no_longer_suggested() {
    let mut app = App::new("sounds-suggested");
    app.until(|state| state.suggested_sounds().is_some());
    let suggested = |state: &LibraryState| {
        let sounds = &state.suggested_sounds().unwrap().sounds;
        sounds.iter().any(|sound| sound.text == "piano house")
    };
    assert!(suggested(&app.state));

    app.describe("piano house");
    app.state.keep_sound_line();
    app.until(|state| {
        state
            .navigation()
            .is_open(&Area::SoundTag("piano house".into()))
    });
    app.state.open_area(Area::Sounds);

    app.until(|state| !suggested(state));
}

// ── Adjusting and removing ──────────────────────────────────────────────

#[test]
fn keeping_a_lower_line_adds_the_songs_it_said_it_would() {
    let mut app = App::adjusting_bowls("sounds-adjust");

    app.state.move_sound_line_below(4);
    assert_eq!(app.state.sound_line_words(), "2 songs would be added.");
    assert_eq!(app.state.keep_sound_line_words(), "Keep 4 songs");
    app.state.keep_sound_line();
    app.until(|state| state.songs_with_open_tag() == 4);

    assert!(!app.state.is_adjusting_sound());
    assert_eq!(app.songs_kept_with(BOWLS), 4);
}

#[test]
fn cancelling_leaves_the_songs_as_they_were() {
    let mut app = App::adjusting_bowls("sounds-cancel");

    app.state.move_sound_line_by_one(false);
    assert_eq!(app.state.sound_line_words(), "1 song would lose this tag.");
    app.state.leave_sound_line();

    assert_eq!(app.state.tag_tab(), TagTab::Songs);
    assert_eq!(app.listed(), ["example", "a"]);
    assert_eq!(app.songs_kept_with(BOWLS), 2);
}

#[test]
fn a_song_taken_off_leaves_songs_and_stays_off_when_the_line_moves_past_it() {
    let mut app = App::with_bowls("sounds-take-off");
    let song = app.state.songs_in_open_area()[1].track.id();
    app.state.select_song(song);

    app.state.switch_sound_for_selected(BOWLS.into(), false);
    app.until(|state| state.songs_with_open_tag() == 1);
    app.until(|state| {
        state
            .selected_details()
            .is_some_and(|details| !details.sounds[0].has_sound)
    });
    assert_eq!(app.listed(), ["example"]);

    app.state.adjust_sound();
    app.until(LibraryState::is_adjusting_sound);
    app.state.move_sound_line_below(3);
    assert_eq!(app.state.keep_sound_line_words(), "Keep 2 songs");
    app.state.keep_sound_line();
    app.until(|state| state.songs_with_open_tag() == 2);

    assert_eq!(app.listed(), ["example", "b"]);
}

#[test]
fn a_removed_sound_tag_leaves_every_song_and_the_sidebar() {
    let mut app = App::with_bowls("sounds-remove");
    app.until(|state| !state.saved_sound_tags().is_empty());

    app.state.remove_open_sound();
    app.until(|state| state.saved_sound_tags().is_empty());

    assert_eq!(app.state.navigation().current(), &Area::Sounds);
    assert!(app.saved().is_empty());
    let notices = app.state.take_notices();
    assert!(notices.iter().all(is_about_genres), "{notices:?}");
}

// ── During an import ────────────────────────────────────────────────────

#[test]
fn a_sound_described_again_during_an_import_keeps_the_import_open() {
    let mut app = App::with_bowls("sounds-import-again");
    app.review_sounds_of_import();

    app.state.find_sound("Singing Bowls");
    app.until(|state| state.sound_problem().is_some());

    assert_eq!(
        app.state.sound_problem(),
        Some("You already have the sound tag \"singing bowls\".")
    );
    assert_eq!(app.state.navigation().current(), &Area::ImportReview);
}

#[test]
fn sound_tags_made_during_an_import_are_listed_and_counted() {
    let mut app = App::new("sounds-import");
    app.review_sounds_of_import();

    for phrase in ["piano house", BOWLS] {
        app.describe(phrase);
        app.state.keep_sound_line();
        app.until(|state| state.sound_line().is_none());
    }
    app.until(|state| state.sound_tags_made_in_import().len() == 2);

    assert_eq!(app.state.navigation().current(), &Area::ImportReview);
    assert_eq!(
        app.state.import_finish_words().unwrap(),
        "Finish: 0 train tags, 0 sets, 2 sound tags (1 undecided will be ignored)"
    );
}

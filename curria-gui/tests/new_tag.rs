//! Creating and teaching a tag, from what the user presses to what the library
//! holds.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

mod support;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use curria::HomeLocation;
use curria::catalog::{Fit, TrackId};
use curria_gui::state::{Answer, Area, LibraryState, TagDraft, TagStatus, TagStep, TeachWay};
use curria_gui::workers::Event;
use support::{TAG, library_of, open, path_of, state_on};

const NEW_TAG: &str = "SUNRISE";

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
        app.state.open_area(Area::Tags);
        app.state.refresh_tracks();
        app.until(|state| state.tag_colours().names() == [TAG]);
        app
    }

    fn teaching_new_tag(name: &str, songs: &[&str]) -> Self {
        let mut app = Self::on(library_of(name, songs));
        app.state.start_new_tag();
        app.state.name_tag(NEW_TAG);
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

    fn until_step(&mut self, step: TagStep) {
        self.until(|state| state.tag_draft().map(TagDraft::step) == Some(step));
    }

    fn until_left(&mut self) {
        self.until(|state| state.tag_draft().is_none());
    }

    fn until_empty_tag(&mut self) {
        self.until(|state| {
            state
                .tag_draft()
                .is_some_and(|draft| draft.tag().is_empty())
        });
    }

    /// Tell the state that saving failed, where the worker says it is done.
    fn fail_saving(&mut self) {
        loop {
            let event = self.events.recv_timeout(Duration::from_secs(10)).unwrap();
            if let Event::TracksRated { request, .. } = event {
                let error = anyhow::anyhow!("The disk is full.");
                return self.state.apply(Event::Error { request, error });
            }
            self.state.apply(event);
        }
    }

    fn answer(&mut self, song: &str, answer: Answer) {
        let track = self.track(song);
        self.state.answer_for_tag(track, answer);
    }

    fn track(&self, song: &str) -> TrackId {
        let library = open(&self.path);
        let track = library.catalog().track_id_at(&path_of(song)).unwrap();
        track.unwrap()
    }

    fn fit_of(&self, song: &str, tag: &str) -> Option<u8> {
        let labels = open(&self.path).labels().labels_for(self.track(song));
        let label = labels.unwrap().into_iter().find(|label| label.name == tag);
        label?.fit.map(Fit::value)
    }

    fn tags(&self) -> Vec<String> {
        open(&self.path)
            .labels()
            .labels_in_creation_order()
            .unwrap()
    }
}

#[test]
fn creating_the_tag_saves_every_answer() {
    let mut app = App::teaching_new_tag("create", &["one", "two", "three"]);
    app.answer("one", Answer::Yes);
    app.answer("two", Answer::Partly);
    app.answer("three", Answer::No);

    app.state.create_tag();

    app.until_step(TagStep::Created);
    assert_eq!(app.fit_of("one", NEW_TAG), Some(5));
    assert_eq!(app.fit_of("two", NEW_TAG), Some(3));
    assert_eq!(app.fit_of("three", NEW_TAG), Some(1));
}

#[test]
fn nothing_is_saved_before_the_tag_is_created() {
    let mut app = App::teaching_new_tag("held", &["one"]);

    app.answer("one", Answer::Yes);

    assert_eq!(app.tags(), [TAG]);
}

#[test]
fn finishing_later_keeps_the_answers_and_offers_to_keep_teaching() {
    let mut app = App::teaching_new_tag("later", &["one", "two"]);
    app.answer("one", Answer::Yes);
    app.answer("two", Answer::Yes);

    app.state.leave_tag();

    app.until_left();
    app.until(|state| state.tag_standings().len() == 2);
    let standings = app.state.tag_standings();
    let created = standings.iter().find(|tag| tag.tag == NEW_TAG).unwrap();
    assert_eq!(created.songs.clear, 2);
    assert_eq!(created.status, TagStatus::JustStarted);
    assert_eq!(created.next_step.words(), "Keep teaching");
}

#[test]
fn leaving_with_no_answers_creates_nothing() {
    let mut app = App::teaching_new_tag("nothing", &["one"]);

    app.state.leave_tag();

    assert!(app.state.tag_draft().is_none());
    assert_eq!(app.tags(), [TAG]);
}

#[test]
fn keeping_on_teaching_starts_from_the_answers_given_before() {
    let mut app = App::teaching_new_tag("again", &["one", "two"]);
    app.answer("one", Answer::Yes);
    app.state.leave_tag();
    app.until(|state| state.tag_standings().len() == 2);
    app.state.keep_teaching(NEW_TAG.into());
    assert_eq!(app.state.tag_draft().unwrap().count(Answer::Yes), 1);
    app.answer("one", Answer::Yes);
    app.answer("two", Answer::Yes);

    app.state.leave_tag();

    app.until_left();
    assert_eq!(app.fit_of("one", NEW_TAG), None);
    assert_eq!(app.fit_of("two", NEW_TAG), Some(5));
}

// ── Starting another tag ────────────────────────────────────────────────

#[test]
fn starting_another_tag_saves_the_answers_and_opens_an_empty_one() {
    let mut app = App::teaching_new_tag("another", &["one", "two"]);
    app.answer("one", Answer::Yes);
    app.answer("two", Answer::Yes);

    app.state.open_new_tag();

    app.until_empty_tag();
    assert_eq!(app.fit_of("one", NEW_TAG), Some(5));
    assert_eq!(app.fit_of("two", NEW_TAG), Some(5));
    assert!(!app.state.tag_draft().unwrap().has_unsaved_answers());
}

#[test]
fn starting_another_tag_with_no_answers_creates_nothing() {
    let mut app = App::teaching_new_tag("another-none", &["one"]);

    app.state.open_new_tag();

    assert_eq!(app.state.tag_draft().unwrap().tag(), "");
    assert_eq!(app.tags(), [TAG]);
}

#[test]
fn a_tag_whose_name_was_taken_stays_open_with_its_answers() {
    let mut app = App::teaching_new_tag("another-taken", &["one"]);
    app.answer("one", Answer::Yes);
    let example = app.track("example");
    let elsewhere = open(&app.path);
    let fit = Fit::new(5).unwrap();
    elsewhere.labels().assign(example, NEW_TAG, fit).unwrap();
    app.state.refresh_tracks();
    app.until(|state| state.tag_colours().names().len() == 2);

    app.state.open_new_tag();

    let draft = app.state.tag_draft().unwrap();
    let problem = "You already have a tag called SUNRISE.";
    assert_eq!(draft.problem(), Some(problem));
    assert_eq!(draft.step(), TagStep::Naming);
    assert_eq!(draft.count(Answer::Yes), 1);
}

#[test]
fn a_tag_that_could_not_be_saved_stays_open_with_its_answers() {
    let mut app = App::teaching_new_tag("another-failed", &["one"]);
    app.answer("one", Answer::Yes);

    app.state.open_new_tag();
    app.fail_saving();

    let draft = app.state.tag_draft().unwrap();
    assert_eq!(draft.tag(), NEW_TAG);
    assert_eq!(draft.count(Answer::Yes), 1);
    assert!(draft.has_unsaved_answers());
    assert!(!app.state.take_notices().is_empty());
}

#[test]
fn starting_another_tag_saves_new_answers_for_one_the_library_has() {
    let mut app = App::on(library_of("another-existing", &["one"]));
    app.state.keep_teaching(TAG.into());
    app.answer("one", Answer::Yes);

    app.state.open_new_tag();

    app.until_empty_tag();
    assert_eq!(app.fit_of("one", TAG), Some(5));
}

#[test]
fn starting_another_tag_twice_while_it_saves_keeps_the_answers() {
    let mut app = App::teaching_new_tag("another-twice", &["one"]);
    app.answer("one", Answer::Yes);

    app.state.open_new_tag();
    app.state.open_new_tag();

    app.until_empty_tag();
    assert_eq!(app.fit_of("one", NEW_TAG), Some(5));
}

// ── Teaching from a playlist ────────────────────────────────────────────

/// A home of playlist files holding these songs, and a playlist of them all.
fn home_with_playlist(root: &Path, songs: &[&str]) -> HomeLocation {
    let (music_dir, playlist_dir) = (root.join("Music"), root.join("Playlists"));
    std::fs::create_dir_all(&music_dir).unwrap();
    std::fs::create_dir_all(&playlist_dir).unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/audio/tone.mp3");
    let mut playlist = String::from("#EXTM3U\n");
    for song in songs {
        let file = music_dir.join(format!("{song}.mp3"));
        std::fs::copy(&fixture, &file).unwrap();
        playlist.push_str(&format!("{}\n", file.display()));
    }
    std::fs::write(playlist_dir.join("Morning.m3u8"), playlist).unwrap();
    HomeLocation::PlaylistFiles {
        music_dir,
        playlist_dir,
    }
}

fn app_with_playlist(name: &str, songs: &[&str]) -> App {
    let path = library_of(name, &[]);
    let home = home_with_playlist(&path.with_extension("home"), songs);
    open(&path).choose_home().run(&home).unwrap();
    let mut app = App::on(path);
    app.state.start_new_tag();
    app.state.name_tag(NEW_TAG);
    app.until(|state| !state.playlists_to_teach_from().is_empty());
    app.state.teach_by(TeachWay::Playlist);
    let playlist = app.state.playlists_to_teach_from().remove(0);
    app.state.choose_playlist_for_tag(playlist);
    app
}

#[test]
fn a_tag_created_from_a_playlist_has_its_songs() {
    let mut app = app_with_playlist("playlist", &["a", "b"]);

    app.state.create_tag();

    app.until_step(TagStep::Created);
    app.until(|state| {
        let standings = state.tag_standings();
        standings
            .iter()
            .any(|tag| tag.tag == NEW_TAG && tag.songs.clear == 2)
    });
    let linked = open(&app.path).homes().training_playlists().unwrap();
    assert_eq!(linked[0].label, NEW_TAG);
}

#[test]
fn a_tag_created_from_an_empty_playlist_waits_for_songs() {
    let mut app = app_with_playlist("empty", &[]);

    app.state.create_tag();

    app.until_step(TagStep::Created);
    let draft = app.state.tag_draft().unwrap();
    assert_eq!(draft.created_headline(), "SUNRISE is waiting for songs");
}

#[test]
fn answers_given_before_choosing_a_playlist_are_kept() {
    let mut app = app_with_playlist("both", &["a"]);
    app.answer("example", Answer::Yes);

    app.state.create_tag();

    app.until_step(TagStep::Created);
    assert_eq!(app.fit_of("example", NEW_TAG), Some(5));
}

// ── Answering with keys ─────────────────────────────────────────────────

impl App {
    /// Describe the tag and wait for the closest songs.
    fn described(name: &str, songs: &[&str]) -> Self {
        let mut app = Self::teaching_new_tag(name, songs);
        app.state.describe_tag("warm and slow");
        app.until(|state| {
            state
                .tag_draft()
                .is_some_and(|draft| draft.shown_songs().len() > 2)
        });
        app
    }

    fn shown(&self, nth: usize) -> TrackId {
        self.state.tag_draft().unwrap().shown_songs()[nth]
    }
}

#[test]
fn key_2_answers_the_selected_song_partly_and_selects_the_next() {
    let mut app = App::described("keys", &["one", "two", "three", "four"]);
    let (third, fourth) = (app.shown(2), app.shown(3));
    app.state.select_for_tag(third);

    app.state.press_key_for_tag("2");

    let draft = app.state.tag_draft().unwrap();
    assert_eq!(draft.answer_for(third), Some(Answer::Partly));
    assert_eq!(draft.selected(), Some(fourth));
}

#[test]
fn keys_1_and_3_answer_yes_and_no() {
    let mut app = App::described("keys-yes-no", &["one", "two", "three"]);
    let (first, second) = (app.shown(0), app.shown(1));

    app.state.press_key_for_tag("1");
    app.state.press_key_for_tag("3");

    let draft = app.state.tag_draft().unwrap();
    assert_eq!(draft.answer_for(first), Some(Answer::Yes));
    assert_eq!(draft.answer_for(second), Some(Answer::No));
}

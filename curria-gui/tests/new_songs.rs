//! Reviewing new songs, from what the user presses to what the library holds.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::TrackId;
use curria_gui::state::{Answer, Area, LibraryState, ReviewAction};
use curria_gui::workers::Event;
use support::{TAG, library_of, open, path_of, state_on};

const CONFIRM: ReviewAction = ReviewAction::Confirm;
const STEP_TAG: ReviewAction = ReviewAction::StepTag(0);

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
}

impl App {
    /// The New songs screen, open on a library where each song is suggested the
    /// tag. The last song is the newest, so it comes first.
    fn with_songs(name: &str, songs: &[&str]) -> Self {
        let path = library_of(name, songs);
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        for song in songs {
            app.suggest(song);
        }
        app.state.open_area(Area::NewSongs);
        app.state.refresh_tracks();
        app.until(|state| state.new_songs().waiting() == songs.len());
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

    fn track(&self, song: &str) -> TrackId {
        let library = open(&self.path);
        let track = library.catalog().track_id_at(&path_of(song)).unwrap();
        track.unwrap()
    }

    fn suggest(&self, song: &str) {
        let track = self.track(song);
        open(&self.path).catalog().suggest(track, TAG).unwrap();
    }

    fn is_open(&self, song: &str) -> bool {
        self.state.new_songs().open().map(|open| open.id()) == Some(self.track(song))
    }

    fn until_plays(&mut self, song: &str) {
        let track = self.track(song);
        self.until(|state| state.player().has_loaded(track) && state.player().is_playing());
    }

    /// The fits saved for a song, once every command so far has been answered.
    /// Commands are answered in order, and this library has no playlists to list.
    fn saved(&mut self, song: &str) -> Vec<(String, Option<u8>)> {
        self.state.refresh_playlists();
        self.until(|state| state.playlists().unavailable().is_some());
        let labels = open(&self.path).catalog().labels_for(self.track(song));
        let labels = labels.unwrap().into_iter();
        labels
            .map(|label| (label.name, label.fit.map(|fit| fit.value())))
            .collect()
    }
}

#[test]
fn the_newest_song_is_open_and_waits_to_be_played() {
    let app = App::with_songs("opens", &["older", "newer"]);

    assert!(app.is_open("newer"));
    assert!(app.state.player().loaded().is_none());
}

#[test]
fn confirming_saves_every_tag_and_plays_the_next_song() {
    let mut app = App::with_songs("confirm", &["older", "newer"]);
    app.state.create_tag_while_reviewing("CHAOS");
    app.state.do_while_reviewing(ReviewAction::StepTag(1));
    app.state.do_while_reviewing(ReviewAction::StepTag(1));

    app.state.do_while_reviewing(CONFIRM);

    app.until_plays("older");
    assert_eq!(
        app.saved("newer"),
        [("CHAOS".into(), Some(1)), (TAG.into(), Some(5))]
    );
}

#[test]
fn leaving_without_confirming_saves_nothing() {
    let mut app = App::with_songs("leave", &["song"]);
    app.state.do_while_reviewing(STEP_TAG);

    app.state.open_area(Area::Library);

    assert_eq!(app.saved("song"), [(TAG.into(), None)]);
}

#[test]
fn undoing_withdraws_the_ratings_and_opens_the_song_again() {
    let mut app = App::with_songs("undo", &["older", "newer"]);
    app.state.do_while_reviewing(CONFIRM);

    app.state.undo_confirmation();

    assert!(app.is_open("newer"));
    assert_eq!(app.saved("newer"), [(TAG.into(), None)]);
}

#[test]
fn the_number_waiting_falls_when_a_song_is_rated_in_the_library_player() {
    let mut app = App::with_songs("elsewhere", &["older", "newer"]);
    app.state.open_area(Area::Library);
    let older = app.track("older");
    app.until(|state| state.tracks().find(older).is_some());
    app.state.play(older, 0.0, [older].into());
    app.until_plays("older");

    app.state.answer_suggestion(Answer::Yes);

    app.until(|state| state.new_songs().waiting() == 1);
    assert!(app.is_open("newer"));
}

#[test]
fn the_open_song_stays_as_it_is_when_suggestions_change_underneath() {
    let mut app = App::with_songs("frozen", &["older", "newer"]);
    let library = open(&app.path);
    for song in ["older", "newer"] {
        let track = app.track(song);
        library
            .catalog()
            .withdraw_unrated_suggestion(track, TAG)
            .unwrap();
    }

    app.state.refresh_tracks();
    app.until(|state| !state.new_songs().songs()[1].has_suggestions());

    let open = app.state.new_songs().open().unwrap();
    assert_eq!(open.answer_for(TAG), Answer::Yes);
}

#[test]
fn a_created_tag_is_the_next_tag_and_yes_on_the_open_song() {
    let mut app = App::with_songs("create", &["song"]);
    app.until(|state| state.review_tags() == [TAG]);

    app.state.create_tag_while_reviewing("CHAOS");

    assert_eq!(app.state.review_tags(), [TAG, "CHAOS"]);
    let open = app.state.new_songs().open().unwrap();
    assert_eq!(open.answer_for("CHAOS"), Answer::Yes);
}

#[test]
fn changing_a_confirmed_song_saves_the_new_answers_and_undo_withdraws_them_all() {
    let mut app = App::with_songs("again", &["older", "newer"]);
    app.state.do_while_reviewing(CONFIRM);
    let newer = app.track("newer");
    app.state.review_song(newer);
    app.state.do_while_reviewing(STEP_TAG);
    app.state.do_while_reviewing(CONFIRM);
    assert!(app.is_open("older"));

    app.state.undo_confirmation();

    assert!(app.is_open("newer"));
    assert_eq!(app.saved("newer"), [(TAG.into(), None)]);
}

#[test]
fn clearing_an_earlier_answer_withdraws_it_and_keeps_the_later_one() {
    let mut app = App::with_songs("clear", &["older", "newer"]);
    app.state.do_while_reviewing(CONFIRM);
    app.state.do_while_reviewing(CONFIRM);
    let newer = app.track("newer");
    app.state.review_song(newer);

    app.state.do_while_reviewing(ReviewAction::ClearAnswer);

    assert!(app.is_open("newer"));
    assert_eq!(app.saved("newer"), [(TAG.into(), None)]);
    assert_eq!(app.saved("older"), [(TAG.into(), Some(5))]);
}

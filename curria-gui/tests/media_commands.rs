//! What the media keys, headphones and Control Center do to playback, on a
//! player that makes no sound.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::TrackId;
use curria_gui::media::MediaCommand;
use curria_gui::state::LibraryState;
use curria_gui::workers::Event;
use support::{SONG_SECS, TAG, library_of, library_suggesting, state_on};

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
}

impl App {
    fn with_songs(name: &str, songs: &[&str]) -> Self {
        Self::on(library_of(name, songs))
    }

    fn on(library: PathBuf) -> Self {
        let (state, events) = state_on(&library);
        let mut app = Self { state, events };
        app.state.refresh_tracks();
        app.until(|state| !state.tracks().is_empty());
        app
    }

    /// Song "a" playing from 1:30, with "b" after it in its list.
    fn playing(name: &str) -> Self {
        let mut app = Self::with_songs(name, &["a", "b"]);
        let list = [app.song("a"), app.song("b")].into();
        let fraction = (90.0 / SONG_SECS) as f32;
        app.state.play(app.song("a"), fraction, list);
        app.until(|state| state.player().is_playing());
        app
    }

    fn paused(name: &str) -> Self {
        let mut app = Self::playing(name);
        app.state.toggle_playback();
        app.until(|state| !state.player().is_playing());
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

    /// Send the command, and apply what the player answers for a moment.
    fn send(&mut self, command: MediaCommand) {
        self.state.apply(Event::Media(command));
        let deadline = Instant::now() + Duration::from_millis(300);
        while let Ok(event) = self.events.recv_deadline(deadline) {
            self.state.apply(event);
        }
    }

    fn song(&self, title: &str) -> TrackId {
        let songs = self.state.tracks().all();
        songs
            .iter()
            .find(|song| song.track.display_title() == title)
            .expect("no such song")
            .track
            .id()
    }

    fn position(&self) -> f64 {
        self.state.player().loaded().unwrap().position_secs
    }
}

#[test]
fn play_or_pause_pauses_a_playing_song() {
    let mut app = App::playing("media-toggle");

    app.send(MediaCommand::PlayOrPause);

    assert!(!app.state.player().is_playing());
}

#[test]
fn pause_leaves_a_paused_song_paused() {
    let mut app = App::paused("media-pause-twice");

    app.send(MediaCommand::Pause);

    assert!(!app.state.player().is_playing());
}

#[test]
fn play_leaves_a_playing_song_playing() {
    let mut app = App::playing("media-play-twice");

    app.send(MediaCommand::Play);

    assert!(app.state.player().is_playing());
}

#[test]
fn a_paused_song_plays_on_from_its_position() {
    let mut app = App::playing("media-position");
    app.send(MediaCommand::Pause);
    assert!((app.position() - 90.0).abs() < 0.1);

    app.send(MediaCommand::Play);

    assert!(app.state.player().is_playing());
    assert!((app.position() - 90.0).abs() < 0.1);
}

#[test]
fn next_plays_the_next_song_in_the_list() {
    let mut app = App::playing("media-next");

    app.send(MediaCommand::Next);

    assert!(app.state.player().has_loaded(app.song("b")));
}

#[test]
fn previous_plays_the_song_before_in_the_list() {
    let mut app = App::playing("media-previous");
    app.send(MediaCommand::Next);

    app.send(MediaCommand::Previous);

    assert!(app.state.player().has_loaded(app.song("a")));
}

#[test]
fn next_in_a_tags_suggestions_plays_the_next_one_and_answers_nothing() {
    let mut app = App::on(library_suggesting("media-suggestions", &["a", "b"]));
    app.state.open_suggestions_of(TAG.into());
    let list = app.state.shown_order();
    app.state.play(app.song("a"), 0.0, list);
    app.until(|state| state.player().is_playing());

    app.send(MediaCommand::Next);

    assert!(app.state.player().has_loaded(app.song("b")));
    assert_eq!(app.state.answer_in_open_tag(app.song("a")), None);
}

#[test]
fn now_playing_shows_the_loaded_song() {
    let app = App::playing("media-now-playing");

    let shown = app.state.now_playing().unwrap();

    assert_eq!(shown.title, "a");
    assert_eq!(shown.duration_secs, Some(SONG_SECS));
    assert!(shown.playing);
}

#[test]
fn a_song_that_could_not_be_played_is_not_shown() {
    let mut app = App::with_songs("media-missing", &["missing"]);
    let missing = app.song("missing");
    app.state.play(missing, 0.0, [missing].into());

    app.until(|state| !state.player().is_opening(&support::path_of("missing")));

    assert_eq!(app.state.now_playing(), None);
}

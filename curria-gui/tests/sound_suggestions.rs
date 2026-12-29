//! A sound tag's Suggestions, from the keys pressed to what the library holds.
//! Term embeddings are cached beforehand, so no model is loaded.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::TrackId;
use curria_gui::state::{Answer, AnswerKey, Area, LibraryState, TagTab};
use curria_gui::workers::Event;
use support::{SONG_SECS, SOUND, library_with_near_misses, open, state_on};

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
}

impl App {
    /// The sound tag, open on Songs, which has none yet.
    fn on_songs(name: &str, songs: &[&str]) -> Self {
        let path = library_with_near_misses(name, songs);
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.load_library();
        app.until(|state| !state.tracks().is_empty() && !state.saved_sound_tags().is_empty());
        app.state.open_area(Area::SoundTag(SOUND.into()));
        app.until(|state| state.suggestions_for_open_tag() > 0);
        app
    }

    /// The tag's Suggestions: "example", then `songs`.
    fn on_suggestions(name: &str, songs: &[&str]) -> Self {
        let mut app = Self::on_songs(name, songs);
        app.open_suggestions();
        app
    }

    fn open_suggestions(&mut self) {
        self.state.open_tag_tab(TagTab::Suggestions);
        self.until(LibraryState::lists_suggestions);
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

    fn listed(&self) -> Vec<String> {
        let songs = self.state.songs_in_open_area();
        songs
            .iter()
            .map(|song| song.track.display_title().to_string())
            .collect()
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

    fn select(&mut self, title: &str) {
        self.state.select_song(self.song(title));
    }

    fn selected(&self) -> Option<String> {
        self.state
            .selected_song()
            .map(|song| song.track.display_title().to_string())
    }

    fn answer(&mut self, title: &str, answer: Answer) {
        self.state.answer_suggested(self.song(title), answer);
    }

    fn answer_of(&self, title: &str) -> Option<Answer> {
        self.state.answer_in_open_tag(self.song(title))
    }

    fn press(&mut self, key: &str) {
        self.state
            .press_answer_key(AnswerKey::for_key(key).expect("the key does nothing"));
    }

    fn until_plays(&mut self, title: &str) {
        let song = self.song(title);
        self.until(|state| state.player().has_loaded(song) && state.player().is_playing());
    }

    /// Wait until the library has the song switched so, or not at all.
    fn saved_switch_becomes(&mut self, title: &str, wanted: Option<bool>) {
        let song = self.song(title);
        let library = open(&self.path);
        let saved = || {
            let songs = library.sound_tags().songs(SOUND).unwrap();
            songs
                .iter()
                .find(|found| found.track_id == song && found.switched)
                .map(|found| found.has_sound)
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        while saved() != wanted && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(saved(), wanted);
    }
}

// ── The tabs ────────────────────────────────────────────────────────────

#[test]
fn a_sound_tag_opens_on_songs_and_counts_its_suggestions() {
    let app = App::on_songs("sound-tabs", &["a", "b"]);

    assert_eq!(app.state.tag_tab(), TagTab::Songs);
    assert_eq!(app.state.songs_with_open_tag(), 0);
    assert_eq!(app.state.suggestions_for_open_tag(), 3);
}

#[test]
fn suggestions_list_the_near_misses_most_alike_first() {
    let app = App::on_suggestions("sound-order", &["a", "b"]);

    assert_eq!(app.listed(), ["example", "a", "b"]);
    let likeness = app.state.likeness_to_open_sound(app.song("a")).unwrap();
    assert!((likeness - 0.1).abs() < 0.01, "{likeness}");
}

#[test]
fn at_most_20_near_misses_are_listed() {
    let songs: Vec<String> = (0..25).map(|nth| format!("song {nth}")).collect();
    let songs: Vec<&str> = songs.iter().map(String::as_str).collect();

    let app = App::on_suggestions("sound-20", &songs);

    assert_eq!(app.listed().len(), 20);
}

#[test]
fn a_song_answered_yes_joins_songs_and_keeps_its_place() {
    let mut app = App::on_suggestions("sound-yes", &["a", "b"]);

    app.answer("a", Answer::Yes);
    app.until(|state| state.songs_with_open_tag() == 1);

    assert_eq!(app.listed(), ["example", "a", "b"]);
    assert_eq!(app.answer_of("a"), Some(Answer::Yes));
    assert_eq!(app.state.suggestions_for_open_tag(), 2);
    app.saved_switch_becomes("a", Some(true));
}

#[test]
fn a_song_answered_no_is_neither_suggested_again_nor_in_songs() {
    let mut app = App::on_suggestions("sound-no", &["a", "b"]);
    app.answer("a", Answer::No);

    app.open_suggestions();
    let suggested = app.listed();
    app.state.open_tag_tab(TagTab::Songs);

    assert_eq!(suggested, ["example", "b"]);
    assert!(app.listed().is_empty());
}

#[test]
fn with_every_near_miss_answered_the_tab_says_there_are_none() {
    let mut app = App::on_suggestions("sound-none", &[]);
    app.answer("example", Answer::No);

    app.state.open_tag_tab(TagTab::Suggestions);
    app.until(|state| state.nothing_listed().starts_with("No songs just miss"));

    assert_eq!(app.state.suggestions_note(), "");
}

// ── Answering ───────────────────────────────────────────────────────────

#[test]
fn key_3_answers_no_then_plays_the_next_song_from_a_third_in() {
    let mut app = App::on_suggestions("sound-key", &["a", "b"]);
    app.select("a");

    app.press("3");

    app.until_plays("b");
    assert_eq!(app.selected(), Some("b".into()));
    let position = app.state.player().loaded().unwrap().position_secs;
    assert!((position - SONG_SECS / 3.0).abs() < 0.1);
    app.saved_switch_becomes("a", Some(false));
}

#[test]
fn key_2_does_nothing() {
    let mut app = App::on_suggestions("sound-partly", &["a", "b"]);
    app.select("a");

    app.press("2");

    assert_eq!(app.answer_of("a"), None);
    assert_eq!(app.selected(), Some("a".into()));
}

#[test]
fn s_goes_on_without_an_answer() {
    let mut app = App::on_suggestions("sound-skip", &["a", "b"]);
    app.select("a");

    app.press("s");

    app.until_plays("b");
    assert_eq!(app.answer_of("a"), None);
    assert!(!app.state.can_undo_answer());
}

#[test]
fn a_yes_cleared_lets_the_song_follow_its_likeness_again() {
    let mut app = App::on_suggestions("sound-clear", &["a", "b"]);
    app.answer("a", Answer::Yes);
    app.saved_switch_becomes("a", Some(true));
    app.select("a");

    app.press("backspace");

    app.saved_switch_becomes("a", None);
    app.until(|state| state.songs_with_open_tag() == 0);
    assert_eq!(app.answer_of("a"), None);
}

#[test]
fn z_takes_a_slip_back_and_selects_its_song() {
    let mut app = App::on_suggestions("sound-undo", &["a", "b"]);
    app.select("a");
    app.press("1");
    app.saved_switch_becomes("a", Some(true));

    app.press("z");

    app.saved_switch_becomes("a", None);
    assert_eq!(app.answer_of("a"), None);
    assert_eq!(app.selected(), Some("a".into()));
}

#[test]
fn z_gives_a_changed_answer_back() {
    let mut app = App::on_suggestions("sound-undo-changed", &["a", "b"]);
    app.answer("a", Answer::Yes);
    app.answer("a", Answer::No);
    app.saved_switch_becomes("a", Some(false));

    app.press("z");

    app.saved_switch_becomes("a", Some(true));
}

#[test]
fn switching_a_suggestion_on_in_its_details_can_be_undone() {
    let mut app = App::on_suggestions("sound-details", &["a", "b"]);
    app.select("a");

    app.state.switch_sound_for_selected(SOUND.into(), true);

    assert_eq!(app.answer_of("a"), Some(Answer::Yes));
    assert!(app.state.can_undo_answer());
}

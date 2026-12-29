//! The user's personal tags, from the keys pressed to what the library holds.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::{Fit, TrackId};
use curria_gui::state::{Answer, AnswerKey, Area, LibraryState};
use curria_gui::workers::Event;
use support::{SONG_SECS, TAG, library_of, library_suggesting, open, path_of, state_on};

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
}

impl App {
    fn with_songs(name: &str, songs: &[&str]) -> Self {
        Self::with_songs_at(library_of(name, songs))
    }

    fn with_songs_at(path: PathBuf) -> Self {
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.refresh_tracks();
        app.until(|state| !state.tracks().is_empty());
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

    /// The tag's Suggestions tab, open on these songs in this order.
    fn with_suggestions(name: &str, songs: &[&str]) -> Self {
        let mut app = Self::with_songs_at(library_suggesting(name, songs));
        app.state.open_suggestions_of(TAG.into());
        app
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

    fn press(&mut self, key: &str) {
        self.state
            .press_answer_key(AnswerKey::for_key(key).expect("the key does nothing"));
    }

    fn until_plays(&mut self, title: &str) {
        let song = self.song(title);
        self.until(|state| state.player().has_loaded(song) && state.player().is_playing());
    }

    fn position(&self) -> f64 {
        self.state.player().loaded().unwrap().position_secs
    }

    /// Wait until a rating, or its undoing, shows in the library.
    fn saved_fit_becomes(&self, song: &str, fit: Option<u8>) {
        let library = open(&self.path);
        let track = library
            .catalog()
            .track_id_at(&path_of(song))
            .unwrap()
            .unwrap();
        let saved = || {
            let labels = library.labels().labels_for(track).unwrap();
            labels
                .iter()
                .find(|label| label.name == TAG)
                .and_then(|label| label.fit)
        };
        let wanted = fit.map(|fit| Fit::new(fit).unwrap());
        let deadline = Instant::now() + Duration::from_secs(5);
        while saved() != wanted && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(saved(), wanted);
    }
}

// ── Overview ────────────────────────────────────────────────────────────

#[test]
fn the_overview_lists_ignored_genres_with_their_songs() {
    let path = library_of("ignored-genres", &["one", "two"]);
    let library = open(&path);
    for song in ["one", "two"] {
        let track = library
            .catalog()
            .track_id_at(&path_of(song))
            .unwrap()
            .unwrap();
        library
            .catalog()
            .set_genre(track, "House; electronic")
            .unwrap();
    }
    library.ignored_genres().ignore("Electronic").unwrap();
    let mut app = App::with_songs_at(path);

    app.until(|state| !state.ignored_genres().is_empty());

    let ignored = app.state.ignored_genres();
    assert_eq!(
        (ignored[0].token.as_str(), ignored[0].songs),
        ("Electronic", 2)
    );
}

#[test]
fn un_ignoring_a_genre_offers_it_for_review_again() {
    let path = library_of("unignore-genre", &["one"]);
    let library = open(&path);
    let track = library
        .catalog()
        .track_id_at(&path_of("one"))
        .unwrap()
        .unwrap();
    library.catalog().set_genre(track, "Tribal").unwrap();
    library.ignored_genres().ignore("Tribal").unwrap();
    let mut app = App::with_songs_at(path.clone());
    app.until(|state| !state.ignored_genres().is_empty());

    app.state.unignore_genre("Tribal");

    app.until(|state| state.ignored_genres().is_empty());
    let pending = open(&path).import_review().pending_genres().unwrap();
    assert_eq!(pending[0].token, "Tribal");
}

#[test]
fn the_overview_says_how_a_new_tag_stands_and_what_to_do_next() {
    let mut app = App::with_songs("standing", &["one"]);

    app.until(|state| !state.tag_standings().is_empty());

    let standing = &app.state.tag_standings()[0];
    assert_eq!(standing.status.words(), "Just started");
    assert_eq!(standing.next_step.words(), "Keep teaching");
}

// ── Answering suggestions ───────────────────────────────────────────────

#[test]
fn key_1_answers_yes_then_plays_the_next_song_from_a_third_in() {
    let mut app = App::with_suggestions("yes", &["a", "b"]);
    app.select("a");

    app.press("1");

    app.until_plays("b");
    assert_eq!(app.selected(), Some("b".into()));
    assert!((app.position() - SONG_SECS / 3.0).abs() < 0.1);
    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn key_2_answers_partly() {
    let mut app = App::with_suggestions("partly", &["a", "b"]);
    app.select("a");

    app.press("2");

    app.saved_fit_becomes("a", Some(3));
}

#[test]
fn key_3_answers_no() {
    let mut app = App::with_suggestions("no", &["a", "b"]);
    app.select("a");

    app.press("3");

    app.saved_fit_becomes("a", Some(1));
}

#[test]
fn a_key_passes_over_songs_already_answered() {
    let mut app = App::with_suggestions("pass-over", &["a", "b", "c"]);
    app.answer("b", Answer::No);
    app.select("a");

    app.press("1");

    app.until_plays("c");
    assert_eq!(app.selected(), Some("c".into()));
}

#[test]
fn answering_the_last_song_leaves_it_selected_and_starts_nothing() {
    let mut app = App::with_suggestions("last", &["a", "b"]);
    app.select("b");

    app.press("1");

    app.saved_fit_becomes("b", Some(5));
    assert_eq!(app.selected(), Some("b".into()));
    assert!(app.state.player().loaded().is_none());
}

#[test]
fn next_song_follows_the_suggestions() {
    let mut app = App::with_suggestions("next", &["a", "b", "c"]);
    app.select("a");
    app.press("1");
    app.until_plays("b");

    app.state.play_next_song();

    app.until_plays("c");
}

#[test]
fn backspace_makes_an_answered_song_a_suggestion_again() {
    let mut app = App::with_suggestions("clear", &["a", "b"]);
    app.answer("a", Answer::No);
    app.answer("b", Answer::Yes);
    app.saved_fit_becomes("b", Some(5));
    app.select("a");

    app.press("backspace");

    app.saved_fit_becomes("a", None);
    app.saved_fit_becomes("b", Some(5));
    assert_eq!(app.selected(), Some("a".into()));
}

#[test]
fn backspace_clears_a_changed_answer_completely() {
    let mut app = App::with_suggestions("clear-changed", &["a", "b"]);
    app.answer("a", Answer::No);
    app.answer("a", Answer::Yes);
    app.saved_fit_becomes("a", Some(5));
    app.select("a");

    app.press("backspace");

    app.saved_fit_becomes("a", None);
}

#[test]
fn s_plays_the_next_song_and_saves_nothing() {
    let mut app = App::with_suggestions("skip", &["a", "b"]);
    app.select("a");

    app.press("s");

    app.until_plays("b");
    assert!((app.position() - SONG_SECS / 3.0).abs() < 0.1);
    assert_eq!(app.selected(), Some("b".into()));
    app.saved_fit_becomes("a", None);
}

#[test]
fn z_after_a_slip_takes_the_answer_back_and_returns_to_its_song() {
    let mut app = App::with_suggestions("undo", &["a", "b"]);
    app.select("a");
    app.press("3");
    app.until_plays("b");
    app.saved_fit_becomes("a", Some(1));

    app.press("z");

    app.saved_fit_becomes("a", None);
    assert_eq!(app.selected(), Some("a".into()));
    let b = app.song("b");
    assert!(app.state.player().has_loaded(b));
}

#[test]
fn z_gives_a_changed_answer_back() {
    let mut app = App::with_suggestions("undo-changed", &["a", "b"]);
    app.answer("a", Answer::Yes);
    app.answer("a", Answer::No);
    app.saved_fit_becomes("a", Some(1));

    app.press("z");

    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn z_gives_a_cleared_answer_back() {
    let mut app = App::with_suggestions("undo-cleared", &["a", "b"]);
    app.answer("a", Answer::Yes);
    app.saved_fit_becomes("a", Some(5));
    app.select("a");
    app.press("backspace");
    app.saved_fit_becomes("a", None);

    app.press("z");

    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn an_answer_is_changed_by_key() {
    let mut app = App::with_suggestions("change", &["a", "b"]);
    app.answer("a", Answer::No);
    app.saved_fit_becomes("a", Some(1));
    app.select("a");

    app.press("1");

    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn a_tag_without_suggestions_lists_the_songs_closest_to_its_yes_songs() {
    let mut app = App::with_songs("closest", &["a", "b", "c"]);

    app.state.open_suggestions_of(TAG.into());

    app.until(|state| !state.songs_in_open_area().is_empty());
    assert_eq!(app.listed(), ["a", "b", "c"]);
}

#[test]
fn at_most_20_closest_songs_are_listed() {
    let songs: Vec<String> = (0..25).map(|nth| format!("song {nth}")).collect();
    let songs: Vec<&str> = songs.iter().map(String::as_str).collect();
    let mut app = App::with_songs("closest-20", &songs);

    app.state.open_suggestions_of(TAG.into());

    app.until(|state| !state.songs_in_open_area().is_empty());
    assert_eq!(app.listed().len(), 20);
}

#[test]
fn a_tag_answered_no_can_be_answered_yes_from_the_songs_details() {
    let mut app = App::with_suggestions("details", &["a"]);
    app.answer("a", Answer::No);
    app.saved_fit_becomes("a", Some(1));
    app.state.open_area(Area::Library);
    app.select("a");

    app.state.answer_for_selected(TAG.into(), Answer::Yes);

    app.saved_fit_becomes("a", Some(5));
}

// ── Renaming and deleting the open tag ──────────────────────────────────

#[test]
fn renaming_the_open_tag_keeps_it_open_under_the_new_name() {
    let mut app = App::with_songs("rename-open", &["one"]);
    app.state.open_area(Area::PersonalTag(TAG.into()));

    app.state.rename_open_tag("SONGFUL");

    app.until(|state| state.tag_colours().names() == ["SONGFUL"]);
    assert_eq!(
        app.state.navigation().current(),
        &Area::PersonalTag("SONGFUL".into())
    );
}

#[test]
fn deleting_the_open_tag_returns_to_the_overview_without_it() {
    let mut app = App::with_songs("delete-open", &["one"]);
    app.state.open_area(Area::PersonalTag(TAG.into()));

    app.until(|state| state.tag_colours().names() == [TAG]);

    app.state.delete_open_tag();

    app.until(|state| state.navigation().current() == &Area::Tags);
    app.until(|state| state.tag_colours().names().is_empty());
}

//! Runs of songs to teach a tag, from the keys pressed to what the library
//! holds.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::{Fit, TrackId};
use curria_gui::state::{Answer, LibraryState, Notice, TeachAction};
use curria_gui::workers::Event;
use support::{SONG_SECS, TAG, current_plays, library_of, open, path_of, state_on};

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

    /// Start a run, and wait for its first song to play.
    fn teach(&mut self) {
        self.state.teach(TAG.into());
        self.until(|state| state.teaching().is_some_and(|run| !run.is_loading()));
        self.until_current_plays();
    }

    fn until_current_plays(&mut self) {
        self.until(current_plays);
    }

    fn press(&mut self, key: &str) {
        self.state
            .do_while_teaching(TeachAction::for_key(key).expect("the key does nothing"));
    }

    fn current(&self) -> Option<String> {
        self.state
            .teaching()?
            .current()
            .map(|song| song.track.display_title().to_string())
    }

    fn songs_left(&self) -> usize {
        self.state.teaching().unwrap().songs_left()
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
            let labels = library.catalog().labels_for(track).unwrap();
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

#[test]
fn a_run_has_ten_songs_when_more_are_left() {
    let songs: Vec<String> = (0..12).map(|nth| format!("song {nth}")).collect();
    let songs: Vec<&str> = songs.iter().map(String::as_str).collect();
    let mut app = App::with_songs("ten", &songs);

    app.teach();

    assert_eq!(app.songs_left(), 10);
}

#[test]
fn a_run_is_as_long_as_what_is_left() {
    let mut app = App::with_songs("few", &["a", "b", "c", "d"]);

    app.teach();

    assert_eq!(app.songs_left(), 4);
    assert!(app.state.teaching().unwrap().is_short());
}

#[test]
fn songs_stay_the_same_when_the_library_is_listed_again_during_a_run() {
    let mut app = App::with_songs("fixed", &["a", "b", "c"]);
    app.teach();
    app.press("1");
    app.saved_fit_becomes("a", Some(5));

    app.state.refresh_tracks();
    app.until(|state| {
        state
            .tracks()
            .find(TrackId(2))
            .is_some_and(|song| !song.labels.is_empty())
    });

    assert_eq!(app.current(), Some("b".into()));
    assert_eq!(app.songs_left(), 2);
}

#[test]
fn key_1_saves_yes_and_asks_about_the_next_song() {
    let mut app = App::with_songs("yes", &["a", "b"]);
    app.teach();

    app.press("1");

    assert_eq!(app.current(), Some("b".into()));
    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn key_2_saves_partly() {
    let mut app = App::with_songs("partly", &["a", "b"]);
    app.teach();

    app.press("2");

    app.saved_fit_becomes("a", Some(3));
}

#[test]
fn key_3_saves_no() {
    let mut app = App::with_songs("no", &["a", "b"]);
    app.teach();

    app.press("3");

    app.saved_fit_becomes("a", Some(1));
}

#[test]
fn s_moves_on_and_leaves_the_song_unrated() {
    let mut app = App::with_songs("skip", &["a", "b"]);
    app.teach();

    app.press("s");
    app.press("1");

    app.saved_fit_becomes("b", Some(5));
    app.saved_fit_becomes("a", None);
}

#[test]
fn the_up_arrow_returns_to_the_previous_song_and_plays_it() {
    let mut app = App::with_songs("previous", &["a", "b"]);
    app.teach();
    app.press("1");
    app.until_current_plays();

    app.press("up");
    app.until_current_plays();

    assert_eq!(app.current(), Some("a".into()));
    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn the_down_arrow_goes_to_the_next_song() {
    let mut app = App::with_songs("next", &["a", "b"]);
    app.teach();

    app.press("down");

    assert_eq!(app.current(), Some("b".into()));
}

#[test]
fn a_song_can_be_picked_from_the_run() {
    let mut app = App::with_songs("pick", &["a", "b", "c"]);
    app.teach();
    let last = app
        .state
        .teaching()
        .unwrap()
        .songs()
        .last()
        .unwrap()
        .0
        .track
        .id();

    app.state.teach_song(last);
    app.until_current_plays();

    assert_eq!(app.current(), Some("c".into()));
}

#[test]
fn answering_again_replaces_the_answer_and_goes_to_the_next_unanswered_song() {
    let mut app = App::with_songs("change", &["a", "b", "c"]);
    app.teach();
    app.press("3");
    app.press("1");
    app.press("up");
    app.press("up");

    app.press("1");

    assert_eq!(app.current(), Some("c".into()));
    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn z_clears_the_answer_of_the_song_gone_back_to_and_stays_on_it() {
    let mut app = App::with_songs("clear", &["a", "b"]);
    app.teach();
    app.press("3");
    app.saved_fit_becomes("a", Some(1));
    app.press("up");

    app.press("z");

    assert_eq!(app.current(), Some("a".into()));
    app.saved_fit_becomes("a", None);
}

#[test]
fn z_clears_a_changed_answer_completely() {
    let mut app = App::with_songs("clear-changed", &["a", "b"]);
    app.teach();
    app.press("3");
    app.press("up");
    app.press("1");
    app.saved_fit_becomes("a", Some(5));
    app.press("up");

    app.press("z");

    app.saved_fit_becomes("a", None);
}

#[test]
fn each_song_starts_a_third_of_the_way_in() {
    let mut app = App::with_songs("start", &["a", "b"]);
    app.teach();
    let first = app.position();

    app.press("1");
    app.until_current_plays();

    assert!((first - SONG_SECS / 3.0).abs() < 0.1, "started at {first}");
    assert!(
        (app.position() - SONG_SECS / 3.0).abs() < 0.1,
        "started at {}",
        app.position()
    );
}

#[test]
fn play_or_pause_pauses_and_plays_the_taught_song_again() {
    let mut app = App::with_songs("space", &["a"]);
    app.teach();

    app.state.play_or_pause_anything();
    app.until(|state| !state.player().is_playing());
    app.state.play_or_pause_anything();
    app.until(|state| state.player().is_playing());
}

#[test]
fn jumping_forward_moves_the_taught_song_ten_seconds_on() {
    let mut app = App::with_songs("right", &["a"]);
    app.teach();

    app.state.jump_forward();

    app.until(|state| state.player().loaded().unwrap().position_secs > 109.9);
    assert!((app.position() - 110.0).abs() < 0.1);
}

#[test]
fn jumping_back_moves_the_taught_song_ten_seconds_back() {
    let mut app = App::with_songs("left", &["a"]);
    app.teach();

    app.state.jump_back();

    app.until(|state| state.player().loaded().unwrap().position_secs < 90.1);
    assert!((app.position() - 90.0).abs() < 0.1);
}

#[test]
fn a_song_whose_file_is_missing_is_passed_over_with_a_note() {
    let mut app = App::with_songs("missing", &["a", "missing", "c"]);
    app.teach();

    app.press("1");
    app.until_current_plays();

    assert_eq!(app.current(), Some("c".into()));
    assert!(
        matches!(app.state.take_notices().as_slice(), [Notice::Info(note)] if note.contains("missing"))
    );
}

#[test]
fn leaving_early_keeps_the_answers_given() {
    let mut app = App::with_songs("leave", &["a", "b", "c"]);
    app.teach();
    app.press("1");

    app.state.finish_teaching();

    assert!(app.state.teaching().is_none());
    app.saved_fit_becomes("a", Some(5));
}

#[test]
fn the_sound_stops_when_the_run_ends() {
    let mut app = App::with_songs("end", &["a"]);
    app.teach();

    app.press("1");

    app.until(|state| !state.player().is_playing());
    assert_eq!(app.current(), None);
    assert_eq!(app.state.teaching().unwrap().count(Answer::Yes), 1);
}

#[test]
fn a_run_that_cannot_start_is_closed_with_an_error() {
    let mut app = App::with_songs("unknown", &["a"]);

    app.state.teach("NEVER USED".into());
    app.until(|state| state.teaching().is_none());

    assert!(matches!(
        app.state.take_notices().as_slice(),
        [Notice::Error(_)]
    ));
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

// ── A tag's songs ───────────────────────────────────────────────────────

#[test]
fn a_suggested_song_answered_no_in_the_tag_list_is_not_the_tag() {
    let path = library_of("tag-list", &["suggested"]);
    let library = open(&path);
    let suggested = library
        .catalog()
        .track_id_at(&path_of("suggested"))
        .unwrap()
        .unwrap();
    library.catalog().suggest(suggested, TAG).unwrap();
    let mut app = App::with_songs_at(path);
    app.state
        .open_area(curria_gui::state::Area::PersonalTag(TAG.into()));
    let listed = app.state.songs_in_open_area();
    assert_eq!(
        listed[0].track.id(),
        suggested,
        "the unsure suggestion comes first"
    );

    app.state.answer_for_open_tag(suggested, Answer::No);

    app.until(|state| {
        state.songs_in_open_area().iter().any(|song| {
            song.track.id() == suggested
                && curria_gui::state::answer_for(song, TAG) == Some(Answer::No)
        })
    });
    app.saved_fit_becomes("suggested", Some(1));
}

// ── Renaming and deleting the open tag ──────────────────────────────────

#[test]
fn renaming_the_open_tag_keeps_it_open_under_the_new_name() {
    use curria_gui::state::Area;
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
    use curria_gui::state::Area;
    let mut app = App::with_songs("delete-open", &["one"]);
    app.state.open_area(Area::PersonalTag(TAG.into()));

    app.until(|state| state.tag_colours().names() == [TAG]);

    app.state.delete_open_tag();

    app.until(|state| state.navigation().current() == &Area::Tags);
    app.until(|state| state.tag_colours().names().is_empty());
}

#[test]
fn teach_mode_starts_on_the_song_the_tag_lists_first() {
    use curria_gui::state::Area;
    let mut app = App::with_songs("teach-mode", &["a", "b", "c"]);
    app.state.open_area(Area::PersonalTag(TAG.into()));
    let first = app.state.songs_in_open_area()[0]
        .track
        .display_title()
        .to_string();

    app.state.teach_least_sure(TAG.into());

    assert_eq!(app.current(), Some(first));
}

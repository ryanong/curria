//! The Sounds screen: finding a sound, saving it, and switching it off for a
//! song, from what the user presses to what the library keeps. Term
//! embeddings are cached beforehand, so no model is loaded.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria_gui::state::{Area, LibraryState, SAVED_GROUP};
use curria_gui::workers::Event;
use support::{library_of, open, state_on};

/// Every song in the support library leans along the first axis.
fn encode(text: &str) -> anyhow::Result<Vec<f32>> {
    let mut embedding = vec![0.0; 512];
    let axis = if text == "tribal drums" { 0 } else { 2 };
    embedding[axis] = 1.0;
    Ok(embedding)
}

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
}

impl App {
    fn on_sounds(name: &str) -> Self {
        let path = library_of(name, &["Farewell Waltz"]);
        open(&path)
            .sound_tags()
            .cache_term_embeddings(&encode)
            .unwrap();
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.refresh_tracks();
        app.until(|state| state.tracks().len() == 2);
        app.state.open_area(Area::Sounds);
        app.until(|state| !state.sounds().groups().is_empty());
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

    fn save_tribal_drums(&mut self) {
        self.state.open_sound("tribal drums".into());
        self.until(|state| state.sounds().songs().len() == 2);
        self.state.save_open_sound();
        self.until(|state| state.sounds().opened_is_saved());
    }
}

#[test]
fn typing_lists_matching_terms_with_their_song_counts() {
    let mut app = App::on_sounds("sounds-filter");

    app.state.filter_sounds("trib".into());
    app.until(|state| state.sounds().groups()[0].terms.len() == 1);

    let term = &app.state.sounds().groups()[0].terms[0];
    assert_eq!((term.term.text.as_str(), term.songs), ("tribal drums", 2));
}

#[test]
fn a_saved_sound_is_listed_first_and_kept_by_the_library() {
    let mut app = App::on_sounds("sounds-save");

    app.save_tribal_drums();

    assert_eq!(app.state.sounds().groups()[0].name, SAVED_GROUP);
    assert_eq!(
        open(&app.path).sound_tags().saved().unwrap(),
        ["tribal drums"]
    );
}

#[test]
fn a_song_switched_off_stays_listed_and_loses_the_sound_tag() {
    let mut app = App::on_sounds("sounds-switch");
    app.save_tribal_drums();
    let waltz = app.state.sounds().songs()[1].track_id;

    app.state.switch_sound(waltz, false);
    app.until(|state| {
        state
            .sounds()
            .opened_summary()
            .is_some_and(|t| t.songs == 1)
    });

    assert_eq!(app.state.sounds().songs().len(), 2);
    let members = open(&app.path)
        .sound_tags()
        .members("tribal drums")
        .unwrap();
    assert!(!members.contains(&waltz));
}

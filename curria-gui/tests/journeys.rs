//! Journeys: creating, renaming, switching between and deleting them, from
//! what the user presses to what the library keeps.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria_gui::state::LibraryState;
use curria_gui::workers::Event;
use support::{library_of, open, state_on};

struct App {
    state: LibraryState,
    events: flume::Receiver<Event>,
    path: PathBuf,
}

impl App {
    fn with_a_journey(name: &str) -> Self {
        let path = library_of(name, &[]);
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.open_latest_journey();
        app.until(|state| state.journey_panel().journey().is_some());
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

    /// Until the worker has sent an event like `wanted`.
    fn until_event(&mut self, wanted: impl Fn(&Event) -> bool) {
        loop {
            let event = self
                .events
                .recv_timeout(Duration::from_secs(10))
                .expect("the event never came");
            let found = wanted(&event);
            self.state.apply(event);
            if found {
                return;
            }
        }
    }

    fn open_name(&self) -> String {
        self.state.journey_panel().journey().unwrap().name.clone()
    }

    fn names(&self) -> Vec<String> {
        let panel = self.state.journey_panel();
        panel
            .entries()
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    /// What the library holds, read afresh.
    fn stored_names(&self) -> Vec<String> {
        let library = open(&self.path);
        let entries = library.journeys().list().unwrap();
        entries.into_iter().map(|entry| entry.name).collect()
    }
}

#[test]
fn a_new_journey_opens_and_joins_the_list() {
    let mut app = App::with_a_journey("create");

    app.state.create_journey();
    app.until(|state| state.journey_panel().entries().len() == 2);

    assert_eq!(app.open_name(), "New journey");
    assert_eq!(app.names(), ["My journey", "New journey"]);
}

#[test]
fn a_renamed_journey_keeps_its_name_in_the_library() {
    let mut app = App::with_a_journey("rename");

    app.state.rename_journey("Friday night");
    app.until_event(|event| matches!(event, Event::JourneySaved { .. }));

    assert_eq!(app.names(), ["Friday night"]);
    assert_eq!(app.stored_names(), ["Friday night"]);
}

#[test]
fn switching_opens_the_chosen_journey() {
    let mut app = App::with_a_journey("switch");
    app.state.create_journey();
    app.until(|state| state.journey_panel().entries().len() == 2);
    let first = app.state.journey_panel().entries()[0].id;

    app.state.open_journey(first);
    app.until(|state| state.journey_panel().journey().unwrap().id == first);

    assert_eq!(app.open_name(), "My journey");
}

#[test]
fn deleting_a_journey_removes_it_and_opens_another() {
    let mut app = App::with_a_journey("delete");
    app.state.create_journey();
    app.until(|state| state.journey_panel().entries().len() == 2);

    app.state.delete_journey();
    app.until(|state| state.journey_panel().entries().len() == 1);

    assert_eq!(app.open_name(), "My journey");
    assert_eq!(app.stored_names(), ["My journey"]);
}

#[test]
fn deleting_the_only_journey_starts_a_new_one() {
    let mut app = App::with_a_journey("delete-last");
    let only = app.state.journey_panel().journey().unwrap().id;

    app.state.delete_journey();
    app.until(|state| state.journey_panel().journey().unwrap().id != only);

    assert_eq!(app.stored_names(), ["My journey"]);
}

#[test]
fn sending_a_journey_leaves_it_waiting_for_approval() {
    let mut app = App::with_a_journey("send");

    app.state.send_journey();
    app.until_event(|event| matches!(event, Event::JourneySent { .. }));

    let library = open(&app.path);
    assert_eq!(library.waiting_changes().list().unwrap().len(), 1);
}

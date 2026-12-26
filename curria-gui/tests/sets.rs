//! Sets: creating, renaming, switching between and deleting them, from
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
    fn with_a_set(name: &str) -> Self {
        let path = library_of(name, &[]);
        let (state, events) = state_on(&path);
        let mut app = Self {
            state,
            events,
            path,
        };
        app.state.open_latest_set();
        app.until(|state| state.set_panel().set().is_some());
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
        self.state.set_panel().set().unwrap().name.clone()
    }

    fn names(&self) -> Vec<String> {
        let panel = self.state.set_panel();
        panel
            .entries()
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    }

    /// What the library holds, read afresh.
    fn stored_names(&self) -> Vec<String> {
        let library = open(&self.path);
        let entries = library.sets().list().unwrap();
        entries.into_iter().map(|entry| entry.name).collect()
    }
}

#[test]
fn a_new_set_opens_and_joins_the_list() {
    let mut app = App::with_a_set("create");

    app.state.create_set();
    app.until(|state| state.set_panel().entries().len() == 2);

    assert_eq!(app.open_name(), "New set");
    assert_eq!(app.names(), ["My set", "New set"]);
}

#[test]
fn a_renamed_set_keeps_its_name_in_the_library() {
    let mut app = App::with_a_set("rename");

    app.state.rename_set("Friday night");
    app.until_event(|event| matches!(event, Event::SetSaved { .. }));

    assert_eq!(app.names(), ["Friday night"]);
    assert_eq!(app.stored_names(), ["Friday night"]);
}

#[test]
fn switching_opens_the_chosen_set() {
    let mut app = App::with_a_set("switch");
    app.state.create_set();
    app.until(|state| state.set_panel().entries().len() == 2);
    let first = app.state.set_panel().entries()[0].id;

    app.state.open_set(first);
    app.until(|state| state.set_panel().set().unwrap().id == first);

    assert_eq!(app.open_name(), "My set");
}

#[test]
fn duplicating_a_set_opens_its_copy() {
    let mut app = App::with_a_set("duplicate");

    app.state.duplicate_open_set();
    app.until(|state| state.set_panel().entries().len() == 2);

    assert_eq!(app.open_name(), "My set copy");
}

#[test]
fn duplicating_a_set_that_is_not_open_opens_its_copy() {
    let mut app = App::with_a_set("duplicate-closed");
    let first = app.state.set_panel().set().unwrap().id;
    app.state.create_set();
    app.until(|state| state.set_panel().entries().len() == 2);

    app.state.duplicate_set(first);
    app.until(|state| state.set_panel().entries().len() == 3);

    assert_eq!(app.open_name(), "My set copy");
}

#[test]
fn a_copy_has_the_edit_made_just_before() {
    let mut app = App::with_a_set("duplicate-edited");

    app.state.rename_set("Friday night");
    app.state.duplicate_open_set();
    app.until(|state| state.set_panel().entries().len() == 2);

    assert_eq!(app.open_name(), "Friday night copy");
}

#[test]
fn deleting_a_set_removes_it_and_opens_another() {
    let mut app = App::with_a_set("delete");
    app.state.create_set();
    app.until(|state| state.set_panel().entries().len() == 2);

    app.state.delete_set();
    app.until(|state| state.set_panel().entries().len() == 1);

    assert_eq!(app.open_name(), "My set");
    assert_eq!(app.stored_names(), ["My set"]);
}

#[test]
fn deleting_the_only_set_starts_a_new_one() {
    let mut app = App::with_a_set("delete-last");
    let only = app.state.set_panel().set().unwrap().id;

    app.state.delete_set();
    app.until(|state| state.set_panel().set().unwrap().id != only);

    assert_eq!(app.stored_names(), ["My set"]);
}

#[test]
fn sending_a_set_leaves_it_waiting_for_approval() {
    let mut app = App::with_a_set("send");

    app.state.send_set();
    app.until_event(|event| matches!(event, Event::SetSent { .. }));

    let library = open(&app.path);
    assert_eq!(library.waiting_changes().list().unwrap().len(), 1);
}

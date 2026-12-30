//! Getting ready to search by sound as the app starts.

mod support;

use std::time::Duration;

use curria_gui::state::LibraryState;
use curria_gui::workers::Event;
use support::{library_of, state_on};

const LONG_ENOUGH_TO_LOAD: Duration = Duration::from_secs(5);

/// Apply what the workers send until searching by sound is ready, or for as
/// long as loading would take.
fn becomes_ready(state: &mut LibraryState, events: &flume::Receiver<Event>) -> bool {
    while let Ok(event) = events.recv_timeout(LONG_ENOUGH_TO_LOAD) {
        state.apply(event);
        if state.is_search_ready() {
            return true;
        }
    }
    false
}

#[test]
#[ignore = "requires the CLAP text model"]
fn search_is_ready_without_a_search_when_no_model_file_is_missing() {
    let (mut state, events) = state_on(&library_of("ready-at-start", &["a"]));

    state.apply(Event::ModelFilesMissing { names: Vec::new() });

    assert!(becomes_ready(&mut state, &events));
}

#[test]
#[ignore = "requires the CLAP text model"]
fn search_is_ready_once_the_last_model_file_is_downloaded() {
    let (mut state, events) = state_on(&library_of("ready-after-download", &["a"]));
    state.apply(Event::ModelFilesMissing {
        names: vec!["tokenizer.json"],
    });

    state.apply(Event::ModelFileDownloaded {
        name: "tokenizer.json",
    });

    assert!(becomes_ready(&mut state, &events));
}

#[test]
#[ignore = "requires the CLAP text model"]
fn search_is_not_made_ready_while_a_model_file_is_missing() {
    let (mut state, events) = state_on(&library_of("not-ready", &["a"]));

    state.apply(Event::ModelFilesMissing {
        names: vec!["tokenizer.json"],
    });

    assert!(!becomes_ready(&mut state, &events));
}

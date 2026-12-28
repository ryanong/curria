//! The open set is read again as an update goes on: a returning song may have
//! taken the place of its new copy.

use curria::catalog::TrackId;
use curria::sets::{Place, Set, SetId};
use curria::{LibraryUpdateReport, UpdateStep};

use super::tests::state_with_set;
use super::*;
use crate::workers::{Event, JobId, JobReport, JobUpdate};

fn friday(songs: [i64; 2]) -> Set {
    let mut set = Set::new(SetId(1), "Friday");
    set.place(TrackId(songs[0]), Place::new(0, 0)).unwrap();
    set.place(TrackId(songs[1]), Place::new(0, 1)).unwrap();
    set
}

fn finish_update(state: &mut LibraryState) {
    state.apply(Event::JobFinished {
        job: JobId(1),
        report: JobReport::Updated(Box::new(LibraryUpdateReport::default())),
    });
}

fn answer_reread(state: &mut LibraryState, set: Set) {
    let request = state.set.reread.expect("the open set was asked for again");
    state.apply(Event::SetOpened {
        request,
        entries: Vec::new(),
        folders: Vec::new(),
        set,
        names: Vec::new(),
    });
}

fn open_songs(state: &LibraryState) -> Vec<TrackId> {
    state.set.set().unwrap().songs().collect()
}

#[test]
fn an_update_puts_the_returning_song_in_the_open_set() {
    let mut state = state_with_set();

    finish_update(&mut state);
    answer_reread(&mut state, friday([1, 4]));

    assert_eq!(open_songs(&state), vec![TrackId(1), TrackId(4)]);
}

#[test]
fn the_open_set_is_read_again_before_the_update_has_finished() {
    let mut state = state_with_set();

    state.apply(Event::JobProgress {
        job: JobId(1),
        update: JobUpdate::Step(UpdateStep::Learn),
    });

    assert!(state.set.reread.is_some());
}

#[test]
fn an_update_that_leaves_the_set_alone_keeps_the_selection_and_undo() {
    let mut state = state_with_set();
    let set = state.set.add_at_end(TrackId(3)).unwrap().unwrap();

    finish_update(&mut state);
    answer_reread(&mut state, set);
    let selected = state.set.selected();
    state.undo_set_edit();

    assert_eq!(selected, Some(TrackId(1)));
    assert_eq!(open_songs(&state), vec![TrackId(1), TrackId(2)]);
}

#[test]
fn an_answer_from_before_an_edit_does_not_take_the_edit_back() {
    let mut state = state_with_set();
    finish_update(&mut state);
    let before_the_edit = state.set.reread.unwrap();
    let edited = state.set.add_at_end(TrackId(3)).unwrap().unwrap();
    state.save_set(edited);

    state.apply(Event::SetOpened {
        request: before_the_edit,
        entries: Vec::new(),
        folders: Vec::new(),
        set: friday([1, 2]),
        names: Vec::new(),
    });

    assert_eq!(open_songs(&state), vec![TrackId(1), TrackId(2), TrackId(3)]);
}

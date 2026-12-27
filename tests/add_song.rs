//! Adding a song to a set or tag from anywhere, and taking that back.

mod support;

use curria::catalog::TrackId;
use curria::sets::{Place, SetId};
use curria::{Library, SongTarget};
use support::{fit, sample_metadata, test_library};

const TAG: &str = "FLOWING";

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&sample_metadata(path))
        .unwrap()
}

fn songs_in(library: &Library, set: SetId) -> Vec<TrackId> {
    library.sets().open(set).unwrap().songs().collect()
}

fn fit_for_tag(library: &Library, song: TrackId) -> Option<u8> {
    let labels = library.labels().labels_for(song).unwrap();
    let label = labels.iter().find(|label| label.name == TAG)?;
    label.fit.map(|fit| fit.value())
}

fn flowing() -> SongTarget {
    SongTarget::PersonalTag(TAG.into())
}

// ── Sets ────────────────────────────────────────────────────────────────

#[test]
fn a_song_added_to_a_set_is_its_last() {
    let library = test_library();
    let first = add_track(&library, "/music/first.mp3");
    let added = add_track(&library, "/music/added.mp3");
    let mut set = library.create_set("Friday", None).unwrap();
    set.place(first, Place::new(2, 0)).unwrap();
    library.save_set(&set).unwrap();

    library
        .add_song()
        .run(added, &SongTarget::Set(set.id))
        .unwrap();

    let stored = library.sets().open(set.id).unwrap();
    assert_eq!(stored.place_of(added), Some(Place::new(2, 1)));
}

#[test]
fn a_song_the_set_has_keeps_its_place() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    let mut set = library.create_set("Friday", None).unwrap();
    set.place(song, Place::new(0, 0)).unwrap();
    library.save_set(&set).unwrap();

    let added = library
        .add_song()
        .run(song, &SongTarget::Set(set.id))
        .unwrap();

    assert_eq!(added, None);
    assert_eq!(library.sets().open(set.id).unwrap(), set);
}

#[test]
fn undoing_takes_the_song_out_of_the_set() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    let set = library.create_set("Friday", None).unwrap().id;
    let added = library.add_song().run(song, &SongTarget::Set(set)).unwrap();

    let is_undone = library.add_song().undo(&added.unwrap()).unwrap();

    assert!(is_undone);
    assert_eq!(songs_in(&library, set), []);
}

#[test]
fn a_song_moved_in_the_set_since_stays_there() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    let set = library.create_set("Friday", None).unwrap().id;
    let added = library.add_song().run(song, &SongTarget::Set(set)).unwrap();
    let mut moved = library.sets().open(set).unwrap();
    moved.place(song, Place::new(0, 0)).unwrap();
    library.save_set(&moved).unwrap();

    let is_undone = library.add_song().undo(&added.unwrap()).unwrap();

    assert!(!is_undone);
    assert_eq!(library.sets().open(set).unwrap(), moved);
}

#[test]
fn undoing_two_adds_in_the_order_they_were_made_takes_both_out() {
    let library = test_library();
    let first = add_track(&library, "/music/first.mp3");
    let second = add_track(&library, "/music/second.mp3");
    let set = library.create_set("Friday", None).unwrap().id;
    let target = SongTarget::Set(set);
    let first_added = library.add_song().run(first, &target).unwrap().unwrap();
    let second_added = library.add_song().run(second, &target).unwrap().unwrap();

    library.add_song().undo(&first_added).unwrap();
    let is_undone = library.add_song().undo(&second_added).unwrap();

    assert!(is_undone);
    assert_eq!(songs_in(&library, set), []);
}

#[test]
fn a_song_moved_within_its_section_since_stays_there() {
    let library = test_library();
    let first = add_track(&library, "/music/first.mp3");
    let song = add_track(&library, "/music/a.mp3");
    let set = library.create_set("Friday", None).unwrap().id;
    let target = SongTarget::Set(set);
    library.add_song().run(first, &target).unwrap();
    let added = library.add_song().run(song, &target).unwrap().unwrap();
    let mut moved = library.sets().open(set).unwrap();
    moved.nudge(song, false).unwrap();
    library.save_set(&moved).unwrap();

    let is_undone = library.add_song().undo(&added).unwrap();

    assert!(!is_undone);
    assert_eq!(songs_in(&library, set), [song, first]);
}

#[test]
fn a_set_deleted_since_leaves_nothing_to_undo() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    let set = library.create_set("Friday", None).unwrap().id;
    let added = library.add_song().run(song, &SongTarget::Set(set)).unwrap();
    library.sets().delete(set).unwrap();

    let is_undone = library.add_song().undo(&added.unwrap()).unwrap();

    assert!(!is_undone);
}

// ── Personal tags ───────────────────────────────────────────────────────

#[test]
fn a_song_answered_no_is_given_the_tag() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    library.labels().assign(song, TAG, fit(1)).unwrap();

    library.add_song().run(song, &flowing()).unwrap();

    assert_eq!(fit_for_tag(&library, song), Some(5));
}

#[test]
fn undoing_brings_an_earlier_partly_back() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    library.labels().assign(song, TAG, fit(3)).unwrap();
    let added = library.add_song().run(song, &flowing()).unwrap();

    let is_undone = library.add_song().undo(&added.unwrap()).unwrap();

    assert!(is_undone);
    assert_eq!(fit_for_tag(&library, song), Some(3));
}

#[test]
fn undoing_removes_a_tag_the_song_did_not_have() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    let added = library.add_song().run(song, &flowing()).unwrap();

    library.add_song().undo(&added.unwrap()).unwrap();

    assert!(library.labels().labels_for(song).unwrap().is_empty());
}

#[test]
fn a_song_that_fully_has_the_tag_is_not_rated_again() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    library.labels().assign(song, TAG, fit(4)).unwrap();

    let added = library.add_song().run(song, &flowing()).unwrap();

    assert_eq!(added, None);
    assert_eq!(fit_for_tag(&library, song), Some(4));
}

#[test]
fn a_tag_answered_again_since_keeps_the_new_answer() {
    let library = test_library();
    let song = add_track(&library, "/music/a.mp3");
    let added = library.add_song().run(song, &flowing()).unwrap();
    library.labels().rate(song, TAG, fit(1)).unwrap();

    let is_undone = library.add_song().undo(&added.unwrap()).unwrap();

    assert!(!is_undone);
    assert_eq!(fit_for_tag(&library, song), Some(1));
}

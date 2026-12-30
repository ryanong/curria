//! Which list next and previous follow.

use curria::catalog::TrackId;

use super::test_tracks::listed;
use super::tests::{state, state_with_set, with_tracks};
use super::{Area, LibraryState, SongOrder};
use crate::playback::PlaybackEvent;
use crate::workers::Event;

/// Songs 1 to 4 in the library.
fn state_with_songs() -> LibraryState {
    let mut state = state();
    with_tracks(&mut state, (1..=4).map(|id| listed(id, &[])).collect());
    state
}

fn order(ids: &[i64]) -> SongOrder {
    ids.iter().map(|&id| TrackId(id)).collect()
}

/// The player starts the song last asked for.
fn start(state: &mut LibraryState, id: i64, from_secs: f64) {
    state.apply(Event::Playback(PlaybackEvent::Started {
        path: format!("/music/{id}.mp3"),
        duration_secs: Some(200.0),
        from_secs,
    }));
}

fn play(state: &mut LibraryState, id: i64, list: SongOrder) {
    state.play(TrackId(id), 0.0, list);
    start(state, id, 0.0);
}

fn is_opening(state: &LibraryState, id: i64) -> bool {
    state.player().is_opening(&format!("/music/{id}.mp3"))
}

#[test]
fn next_follows_the_order_a_sorted_list_was_shown_in() {
    let mut state = state_with_songs();
    play(&mut state, 3, order(&[4, 3, 1, 2]));

    state.play_next_song();

    assert!(is_opening(&state, 1));
}

#[test]
fn next_still_follows_the_list_after_the_song_it_played() {
    let mut state = state_with_songs();
    play(&mut state, 3, order(&[4, 3, 1, 2]));
    state.play_next_song();
    start(&mut state, 1, 0.0);

    state.play_next_song();

    assert!(is_opening(&state, 2));
}

#[test]
fn next_from_a_set_plays_the_sets_next_song() {
    let mut state = state_with_set();
    let set = state.set_order();
    play(&mut state, 1, set);
    state.open_area(Area::Library);

    state.play_next_song();

    assert!(is_opening(&state, 2));
}

#[test]
fn a_song_of_the_open_set_is_listed_in_the_set() {
    let state = state_with_set();

    assert_eq!(state.list_beside_set_with(TrackId(2)), order(&[1, 2]));
}

#[test]
fn next_after_the_last_song_plays_nothing() {
    let mut state = state_with_songs();
    play(&mut state, 2, order(&[1, 2]));

    state.play_next_song();

    assert!((1..=4).all(|id| !is_opening(&state, id)));
}

#[test]
fn a_song_no_longer_in_the_library_is_skipped() {
    let mut state = state_with_songs();
    play(&mut state, 1, order(&[1, 99, 2]));

    state.play_next_song();

    assert!(is_opening(&state, 2));
}

#[test]
fn playing_from_the_player_bar_keeps_the_list() {
    let mut state = state_with_songs();
    play(&mut state, 1, order(&[1, 4]));

    state.play_loaded(0.5);
    start(&mut state, 1, 100.0);

    state.play_next_song();
    assert!(is_opening(&state, 4));
}

#[test]
fn the_loaded_song_played_from_its_details_keeps_the_list() {
    let mut state = state_with_songs();
    play(&mut state, 1, order(&[1, 4]));

    state.play_in_details(TrackId(1), 0.5, order(&[1, 2]));
    start(&mut state, 1, 100.0);

    state.play_next_song();
    assert!(is_opening(&state, 4));
}

#[test]
fn another_song_played_from_its_details_follows_the_open_list() {
    let mut state = state_with_songs();
    play(&mut state, 1, order(&[1, 4]));

    state.play_in_details(TrackId(2), 0.0, order(&[2, 3]));
    start(&mut state, 2, 0.0);

    state.play_next_song();
    assert!(is_opening(&state, 3));
}

#[test]
fn halfway_through_a_sets_last_song_only_half_of_that_song_is_left() {
    let mut state = state_with_set();
    let tracks = [1, 2].map(|id| {
        let mut track = listed(id, &[]);
        track.track.source.duration_secs = Some(200.0);
        track
    });
    with_tracks(&mut state, tracks.into());
    let set = state.set_order();
    state.play(TrackId(2), 0.5, set);
    start(&mut state, 2, 100.0);

    let moment = state.playing_moment().unwrap();

    assert_eq!((moment.played_secs, moment.left_secs), (300.0, 100.0));
}

#[test]
fn a_song_outside_the_open_set_is_nowhere_in_it() {
    let mut state = state_with_set();
    play(&mut state, 3, order(&[3]));

    assert_eq!(state.playing_moment(), None);
}

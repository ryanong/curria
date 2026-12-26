//! What a search's rows play and add, and why the details say it found a song.

use curria::catalog::TrackId;
use curria::sets::{SetEntry, SetId};

use super::test_tracks::report_ranking;
use super::tests::{state, state_with_set, titled, with_tracks};
use super::{Area, LibraryState, NameRow, Scope};
use crate::playback::PlaybackEvent;
use crate::workers::{Event, RequestId};

/// Song 1 matches "orion" by name only, and song 2 by sound only.
fn state_searching_orion() -> LibraryState {
    let mut state = state();
    with_tracks(
        &mut state,
        vec![titled(1, "Orion", 50.0), titled(2, "Dusk", 50.0)],
    );
    state.search_for("orion".into());
    // The search worker's own request, answered here in its place.
    state.search.awaiting(RequestId(900), "orion".into());
    let report = report_ranking(&state.tracks, &[2]);
    state.apply(Event::SearchResults {
        request: RequestId(900),
        report,
    });
    state
}

fn full_reason(state: &LibraryState, song: i64) -> Option<&str> {
    state
        .why_found(TrackId(song))
        .map(|reason| reason.full.as_str())
}

#[test]
fn a_sound_result_says_why_it_was_found() {
    let state = state_searching_orion();

    assert_eq!(full_reason(&state, 2), Some("50% like it"));
}

#[test]
fn a_song_that_is_only_a_name_match_gives_no_reason() {
    let state = state_searching_orion();

    assert_eq!(full_reason(&state, 1), None);
}

#[test]
fn clearing_the_search_takes_the_reason_away_and_keeps_the_song_selected() {
    let mut state = state_searching_orion();
    state.select_song(TrackId(2));

    state.clear_search();

    assert_eq!(full_reason(&state, 2), None);
    assert_eq!(state.selected_id(), Some(TrackId(2)));
}

#[test]
fn no_reason_is_given_where_the_sound_results_are_not_shown() {
    let mut state = state_searching_orion();

    state.choose_scope(Scope::Name);

    assert_eq!(full_reason(&state, 2), None);
}

#[test]
fn a_search_left_in_library_gives_no_reason_in_a_tag() {
    let mut state = state_searching_orion();

    state.open_area(Area::PersonalTag("STILL".into()));

    assert_eq!(full_reason(&state, 2), None);
}

#[test]
fn next_among_name_matches_skips_a_set() {
    let mut state = state();
    with_tracks(
        &mut state,
        vec![titled(1, "Sunday", 50.0), titled(2, "Sunday Drums", 50.0)],
    );
    state.type_query("sunday".into());
    let set = NameRow::Set(SetEntry {
        id: SetId(7),
        name: "Sunday Wave".into(),
        folder: None,
        song_count: 14,
        length_secs: 4360.0,
        songs: Vec::new(),
    });
    state.name_rows.insert(1, set);
    state.play(TrackId(1), 0.0, state.name_order());
    state.apply(Event::Playback(PlaybackEvent::Started {
        path: "/music/1.mp3".into(),
        duration_secs: Some(200.0),
        from_secs: 0.0,
    }));

    state.play_next_song();

    assert!(state.player().is_opening("/music/2.mp3"));
}

#[test]
fn a_name_match_added_beside_a_set_goes_after_the_selected_song() {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![
            titled(1, "Opening", 50.0),
            titled(2, "Next", 50.0),
            titled(3, "Orion II", 50.0),
        ],
    );
    state.open_area(Area::Set(SetId(1)));
    state.select_set_song(TrackId(1));
    state.type_query("orion".into());

    state.add_or_remove_song(state.name_order()[0]);

    let songs: Vec<_> = state.set_order().iter().map(|song| song.0).collect();
    assert_eq!(songs, [1, 3, 2]);
}

#[test]
fn a_name_match_beside_a_set_is_played_from_the_name_matches() {
    let mut state = state_searching_orion();

    state.search.fail();

    assert_eq!(
        state.list_beside_set_with(TrackId(1)),
        state.name_order()
    );
}

//! The Library narrowed to an artist: what it lists, and leaving it.

use curria::catalog::TrackId;
use curria::sets::{SetEntry, SetId};

use super::test_tracks::{by, report_ranking};
use super::tests::{state, titled, with_tracks};
use super::*;
use crate::playback::PlaybackEvent;
use crate::workers::Event;

/// Songs 1 and 3 by Harold Budd, and 2 by Kora.
fn library() -> LibraryState {
    let mut state = state();
    with_tracks(
        &mut state,
        vec![
            by(titled(1, "Little Heart", 20.0), "Harold Budd"),
            by(titled(2, "Heart Drums", 60.0), "Kora"),
            by(titled(3, "Juno", 20.0), "Harold Budd"),
        ],
    );
    state
}

fn go_to_artist_of(state: &mut LibraryState, song: i64) {
    let artist = state.artist_of(TrackId(song)).unwrap();
    state.go_to(artist, TrackId(song));
}

fn narrowed_to_budd() -> LibraryState {
    let mut state = library();
    go_to_artist_of(&mut state, 1);
    state
}

/// Search, with the worker's answer given here in its place.
fn search_finding(state: &mut LibraryState, query: &str, found: &[i64]) {
    state.search_for(query.into());
    state.search.awaiting(RequestId(900), query.into());
    let report = report_ranking(&state.tracks, found);
    state.apply(Event::SearchResults {
        request: RequestId(900),
        report,
    });
}

fn shown(state: &LibraryState) -> Vec<i64> {
    state.shown_order().iter().map(|song| song.0).collect()
}

#[test]
fn going_to_an_artist_lists_all_their_songs_with_the_song_selected() {
    let mut state = library();
    search_finding(&mut state, "warm piano", &[2]);
    state.filter_songs(SongFilter::Untagged);
    state.filter_by_label(Some("STILL".into()));
    state.open_area(Area::Tags);

    go_to_artist_of(&mut state, 3);

    assert_eq!(state.navigation().current(), &Area::Library);
    assert_eq!(shown(&state), [1, 3]);
    assert_eq!(state.selected_id(), Some(TrackId(3)));
}

#[test]
fn a_search_by_sound_finds_only_the_artists_songs() {
    let mut state = narrowed_to_budd();

    search_finding(&mut state, "warm piano", &[2, 3, 1]);

    assert_eq!(shown(&state), [3, 1]);
}

#[test]
fn a_search_by_name_finds_only_the_artists_songs_and_no_set() {
    let mut state = narrowed_to_budd();
    let set = SetEntry {
        id: SetId(7),
        name: "Heart Wave".into(),
        folder: None,
        song_count: 0,
        length_secs: 0.0,
        songs: Vec::new(),
    };
    state.names.fold_sets(std::slice::from_ref(&set));
    state.set.receive_entries(vec![set]);

    state.type_query("heart".into());

    let [NameRow::Song(song)] = state.name_rows() else {
        panic!("one song expected, got {:?}", state.name_rows());
    };
    assert_eq!(song.listed.track.id(), TrackId(1));
}

#[test]
fn the_next_song_is_the_artists_next() {
    let mut state = narrowed_to_budd();
    state.play(TrackId(1), 0.0, state.shown_order());
    state.apply(Event::Playback(PlaybackEvent::Started {
        path: "/music/1.mp3".into(),
        duration_secs: Some(200.0),
        from_secs: 0.0,
    }));

    state.play_next_song();

    assert!(state.player().is_opening("/music/3.mp3"));
}

#[test]
fn clearing_the_artist_lists_every_song_with_the_selection_kept() {
    let mut state = narrowed_to_budd();

    state.stop_narrowing();

    assert_eq!(shown(&state), [1, 2, 3]);
    assert_eq!(state.selected_id(), Some(TrackId(1)));
}

#[test]
fn clearing_the_artist_searches_the_whole_library_again() {
    let mut state = narrowed_to_budd();
    search_finding(&mut state, "warm piano", &[3, 1]);

    state.stop_narrowing();

    assert!(state.search().is_pending());
    assert_eq!(state.search().query(), "warm piano");
}

#[test]
fn the_artist_stays_while_the_user_visits_another_area() {
    let mut state = narrowed_to_budd();

    state.open_area(Area::Tags);
    state.open_area(Area::Library);

    assert_eq!(shown(&state), [1, 3]);
}

#[test]
fn beside_a_set_songs_by_anyone_are_suggested() {
    let mut state = tests::state_with_set();
    with_tracks(
        &mut state,
        vec![
            by(titled(3, "Little Heart", 20.0), "Harold Budd"),
            by(titled(4, "Heart Drums", 60.0), "Kora"),
        ],
    );
    go_to_artist_of(&mut state, 3);

    state.open_area(Area::Set(SetId(1)));

    assert_eq!(shown(&state), [3, 4]);
}

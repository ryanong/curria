//! Whole library beside a set: what it lists, what it leaves alone, and how
//! long it stays chosen.

use std::path::PathBuf;

use curria::ListedTrack;
use curria::catalog::TrackId;
use curria::features::MusicalKey;
use curria::infra::config::KeyNotation;
use curria::sets::{IntensityLevel, NextMode, Place, Set, SetId};

use super::test_tracks::report_ranking;
use super::tests::{answer_ranking, named_songs, state, state_with_set, titled, with_tracks};
use super::{Area, LibraryState, RowKey, WhatNext};
use crate::track_column::TrackColumn;
use crate::workers::{Event, RequestId};

fn shown(state: &LibraryState) -> Vec<i64> {
    state.shown_order().iter().map(|song| song.0).collect()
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

fn open_another_set(state: &mut LibraryState) {
    let mut set = Set::new(SetId(2), "Sunday");
    set.place(TrackId(3), Place::new(0, 0)).unwrap();
    set.place(TrackId(4), Place::new(0, 1)).unwrap();
    state.set.awaiting_for_test(RequestId(6));
    state.apply(Event::SetOpened {
        request: RequestId(6),
        entries: Vec::new(),
        folders: Vec::new(),
        set,
        names: Vec::new(),
    });
    state.open_area(Area::Set(SetId(2)));
    state.select_set_song(TrackId(3));
}

/// A config file of the test's own, named for it.
fn scratch_config(test: &str, text: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("curria-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("config.toml");
    std::fs::write(&file, text).unwrap();
    file
}

#[test]
fn a_chosen_level_stays_as_it_is_when_another_song_is_selected() {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![
            titled(1, "Opening", 40.0),
            titled(2, "Next", 80.0),
            titled(3, "Lift", 60.0),
            titled(4, "Peak", 80.0),
        ],
    );
    state.choose_intensity_level(IntensityLevel::new(7));
    assert_eq!(state.compared_level(), IntensityLevel::new(5));

    state.select_set_song(TrackId(2));

    assert_eq!(state.compared_level(), IntensityLevel::new(10));
    assert_eq!(shown(&state), [3]);
}

#[test]
fn opening_another_set_goes_back_to_any_intensity() {
    let mut state = state_with_set();
    state.choose_intensity_level(IntensityLevel::new(7));

    open_another_set(&mut state);

    assert_eq!(state.set_panel().intensity_level(), None);
}

#[test]
fn whole_library_lists_every_song_in_the_librarys_order() {
    let mut state = state_with_set();
    answer_ranking(&mut state, &[(4, 90), (3, 60)]);
    state.choose_intensity_level(IntensityLevel::new(3));

    state.choose_what_next(WhatNext::WholeLibrary);

    assert_eq!(shown(&state), [1, 2, 3, 4]);
    assert_eq!(state.suggestion_fit(TrackId(4)), None);
}

#[test]
fn whole_library_keeps_every_result_by_feel_in_the_searchs_order() {
    let mut state = state_with_set();
    answer_ranking(&mut state, &[(4, 90), (3, 60)]);
    state.choose_what_next(WhatNext::WholeLibrary);

    search_finding(&mut state, "flowing and ethereal", &[3, 1, 4, 2]);

    assert_eq!(shown(&state), [3, 1, 4, 2]);
}

#[test]
fn whole_library_asks_for_no_ranking() {
    let mut state = state_with_set();
    answer_ranking(&mut state, &[(4, 90)]);
    state.choose_what_next(WhatNext::WholeLibrary);

    state.select_set_song(TrackId(2));

    assert!(state.set.ranking_asked.is_none());
}

#[test]
fn whole_library_marks_no_key() {
    let mut state = state_with_set();
    with_tracks(&mut state, vec![in_key(1, "8A"), in_key(3, "8A")]);
    assert!(state.key_blends(TrackId(3)));

    state.choose_what_next(WhatNext::WholeLibrary);

    assert!(!state.key_blends(TrackId(3)));
}

#[test]
fn a_name_match_in_whole_library_gives_its_place_and_no_fit_or_direction() {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![titled(1, "Opening", 60.0), titled(2, "Orion", 20.0)],
    );
    answer_ranking(&mut state, &[(2, 70)]);
    state.choose_what_next(WhatNext::WholeLibrary);

    state.type_query("orion".into());

    let songs = named_songs(&state);
    assert_eq!(songs[0].song_in_set, Some(2));
    assert_eq!((songs[0].fit, songs[0].direction), (None, None));
}

#[test]
fn a_song_added_from_whole_library_goes_after_the_selected_one() {
    let mut state = state_with_set();
    state.choose_what_next(WhatNext::WholeLibrary);

    state.add_or_remove_song(TrackId(4));

    let songs: Vec<_> = state.set_order().iter().map(|song| song.0).collect();
    assert_eq!(songs, [1, 4, 2]);
}

#[test]
fn selecting_another_song_changes_nothing_in_whole_library() {
    let mut state = state_with_set();
    state.choose_what_next(WhatNext::WholeLibrary);

    state.select_set_song(TrackId(2));

    assert_eq!(state.what_next(), WhatNext::WholeLibrary);
    assert_eq!(shown(&state), [1, 2, 3, 4]);
}

#[test]
fn whole_library_stays_chosen_in_another_set() {
    let mut state = state_with_set();
    state.choose_what_next(WhatNext::WholeLibrary);

    open_another_set(&mut state);

    assert_eq!(state.what_next(), WhatNext::WholeLibrary);
}

#[test]
fn between_goes_back_to_after_in_another_set() {
    let mut state = state_with_set();
    state.choose_what_next(WhatNext::Between);

    open_another_set(&mut state);

    assert_eq!(state.what_next(), WhatNext::After);
}

#[test]
fn before_asks_for_songs_to_lead_into_the_selected_one() {
    let mut state = state_with_set();

    state.choose_what_next(WhatNext::Before);

    let (_, key) = state.set.ranking_asked.expect("a ranking was asked for");
    assert_eq!((key.selected, key.mode), (TrackId(1), NextMode::Before));
}

#[test]
fn a_song_added_from_before_goes_before_the_selected_one() {
    let mut state = state_with_set();
    state.select_set_song(TrackId(2));
    state.choose_what_next(WhatNext::Before);

    state.add_or_remove_song(TrackId(4));

    let songs: Vec<_> = state.set_order().iter().map(|song| song.0).collect();
    assert_eq!(songs, [1, 4, 2]);
}

#[test]
fn before_goes_back_to_after_in_another_set() {
    let mut state = state_with_set();
    state.choose_what_next(WhatNext::Before);

    open_another_set(&mut state);

    assert_eq!(state.what_next(), WhatNext::After);
}

#[test]
fn after_the_last_song_between_gives_way_to_after() {
    let mut state = state_with_set();
    state.choose_what_next(WhatNext::Between);

    state.select_set_song(TrackId(2));

    assert_eq!(state.what_next(), WhatNext::After);
}

fn in_key(id: i64, key: &str) -> ListedTrack {
    let mut song = titled(id, "Song", 50.0);
    song.key = MusicalKey::read(key);
    song
}

#[test]
fn a_set_sorts_by_key_round_the_wheel_within_each_section() {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![
            in_key(1, "10A"),
            in_key(2, "2A"),
            in_key(3, "12B"),
            in_key(4, "1B"),
        ],
    );
    let mut set = Set::new(SetId(1), "Friday");
    set.add_section("End", 1).unwrap();
    for (song, place) in [(1, (0, 0)), (2, (0, 1)), (3, (1, 0)), (4, (1, 1))] {
        set.place(TrackId(song), Place::new(place.0, place.1))
            .unwrap();
    }
    state.set.awaiting_for_test(RequestId(6));
    state.apply(Event::SetOpened {
        request: RequestId(6),
        entries: Vec::new(),
        folders: Vec::new(),
        set,
        names: Vec::new(),
    });

    state.sort_set(TrackColumn::Key);

    let songs: Vec<_> = state.set_order().iter().map(|song| song.0).collect();
    assert_eq!(songs, [2, 1, 4, 3]);
}

#[test]
fn keys_are_marked_the_same_however_they_are_written() {
    let file = scratch_config("keys-marked", "");
    let mut state = state_with_set();
    state.keep_settings_in(file);
    with_tracks(
        &mut state,
        vec![
            in_key(1, "8A"),
            in_key(3, "8A"),
            in_key(4, "9A"),
            in_key(5, "2B"),
        ],
    );

    for notation in KeyNotation::ALL {
        state.choose_key_notation(notation);

        let marked = [3, 4, 5].map(|song| state.key_blends(TrackId(song)));
        assert_eq!(marked, [true, true, false], "{notation:?}");
    }
}

#[test]
fn song_details_and_the_player_give_the_key_as_chosen_and_how_it_mixes() {
    let file = scratch_config("key-words", "");
    let mut state = state_with_set();
    state.keep_settings_in(file);
    with_tracks(
        &mut state,
        vec![in_key(1, "8A"), in_key(3, "8A"), in_key(4, "9A")],
    );
    let words = |state: &LibraryState, song| {
        let key = RowKey::of(state.tracks().find(TrackId(song)).unwrap());
        state.key_words(TrackId(song), key.as_ref())
    };
    let expected = [
        (KeyNotation::Camelot, "8A same key", "9A blends"),
        (KeyNotation::Musical, "Am same key", "Em blends"),
        (KeyNotation::Both, "8A Am same key", "9A Em blends"),
    ];

    for (notation, same, blending) in expected {
        state.choose_key_notation(notation);

        assert_eq!(words(&state, 3), same);
        assert_eq!(words(&state, 4), blending);
    }
}

#[test]
fn choosing_after_brings_the_suggestions_back() {
    let mut state = state_with_set();
    answer_ranking(&mut state, &[(4, 90), (3, 60)]);
    state.choose_what_next(WhatNext::WholeLibrary);

    state.choose_what_next(WhatNext::After);

    assert_eq!(shown(&state), [4, 3]);
}

#[test]
fn whole_library_is_still_chosen_after_a_restart() {
    let file = scratch_config("whole-library-kept", "");
    let mut before = state_with_set();
    before.keep_settings_in(file.clone());
    before.choose_what_next(WhatNext::WholeLibrary);

    let mut after = state();
    after.keep_settings_in(file);
    open_another_set(&mut after);

    assert_eq!(after.what_next(), WhatNext::WholeLibrary);
}

#[test]
fn suggestions_chosen_again_are_still_chosen_after_a_restart() {
    let file = scratch_config("suggestions-kept", "[sets]\nwhole_library = true\n");
    let mut before = state_with_set();
    before.keep_settings_in(file.clone());
    before.choose_what_next(WhatNext::After);

    let mut after = state();
    after.keep_settings_in(file);

    assert_eq!(after.what_next(), WhatNext::After);
}

#[test]
fn remembering_whole_library_keeps_the_files_other_values() {
    let file = scratch_config(
        "other-values-kept",
        "# mine\n[sound]\noutput = \"Scarlett 2i2\"\n",
    );
    let mut state = state_with_set();
    state.keep_settings_in(file.clone());

    state.choose_what_next(WhatNext::WholeLibrary);

    let text = std::fs::read_to_string(file).unwrap();
    assert!(text.contains("# mine\n[sound]\noutput = \"Scarlett 2i2\""));
    assert_eq!(state.settings().chosen_output(), Some("Scarlett 2i2"));
}

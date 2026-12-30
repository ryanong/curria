//! The Library's filters and those beside a set: what each narrows, how long
//! it stays, and sorting beside a set.

use curria::catalog::TrackId;
use curria::features::MusicalKey;
use curria::sets::{IntensityLevel, Place, Set, SetEntry, SetId};
use curria::sound_tags::vocabulary::Term;
use curria::{ListedTrack, TermSummary};

use super::test_tracks::{listed, report_ranking, sounding, with_fit};
use super::tests::{answer_ranking, named_songs, state, state_with_set, titled, with_tracks};
use super::{Area, KeyFilter, LibraryState, WhatNext};
use crate::track_column::TrackColumn;
use crate::workers::{Event, RequestId, SearchReach};

fn in_key(id: i64, words: &str) -> ListedTrack {
    let mut song = listed(id, &[]);
    song.key = MusicalKey::read(words);
    song
}

fn wants_key(state: &mut LibraryState, words: &str) {
    let key = MusicalKey::read(words).unwrap();
    state.change_filters(|filters| filters.key = KeyFilter::Is(key));
}

fn wants_blending_keys(state: &mut LibraryState) {
    state.change_filters(|filters| filters.key = KeyFilter::Blends);
}

fn shown(state: &LibraryState) -> Vec<i64> {
    state.shown_order().iter().map(|song| song.0).collect()
}

/// Friday, open, has songs 1 (8A) and 2 (3A), song 1 selected. Songs 3 (9A),
/// 4 (3B) and 5 (8A) are ranked in that order.
fn beside_friday() -> LibraryState {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![
            in_key(1, "8A"),
            in_key(2, "3A"),
            in_key(3, "9A"),
            in_key(4, "3B"),
            in_key(5, "8A"),
        ],
    );
    answer_ranking(&mut state, &[(3, 90), (4, 80), (5, 70)]);
    state
}

fn open_sunday(state: &mut LibraryState) {
    let mut set = Set::new(SetId(2), "Sunday");
    set.place(TrackId(3), Place::new(0, 0)).unwrap();
    state.set.awaiting_for_test(RequestId(6));
    state.apply(Event::SetOpened {
        request: RequestId(6),
        entries: Vec::new(),
        folders: Vec::new(),
        set,
        names: Vec::new(),
    });
    state.open_area(Area::Set(SetId(2)));
}

/// The latest search answered here, in the worker's place.
fn found(state: &mut LibraryState, songs: &[i64]) {
    let query = state.search.query().to_string();
    state.search.awaiting(RequestId(900), query);
    let report = report_ranking(&state.tracks, songs);
    state.apply(Event::SearchResults {
        request: RequestId(900),
        report,
    });
}

fn saved_sound(term: &str) -> TermSummary {
    TermSummary {
        term: Term {
            text: term.into(),
            group: "Instruments".into(),
            threshold: 0.3,
        },
        songs: 1,
        saved: true,
    }
}

// ── Apart ───────────────────────────────────────────────────────────────

#[test]
fn a_library_filter_narrows_nothing_beside_a_set_and_applies_again_after() {
    let mut state = beside_friday();
    state.open_area(Area::Library);
    wants_key(&mut state, "8A");

    state.open_area(Area::Set(SetId(1)));
    assert_eq!(shown(&state), [3, 4, 5]);

    state.open_area(Area::Library);
    assert_eq!(shown(&state), [1, 5]);
}

#[test]
fn a_set_filter_narrows_nothing_in_the_library_and_applies_again_after() {
    let mut state = beside_friday();
    wants_key(&mut state, "8A");
    assert_eq!(shown(&state), [5]);

    state.open_area(Area::Library);
    assert_eq!(shown(&state), [1, 2, 3, 4, 5]);

    state.open_area(Area::Set(SetId(1)));
    assert_eq!(shown(&state), [5]);
}

#[test]
fn opening_another_set_clears_the_filters_beside_it() {
    let mut state = beside_friday();
    wants_key(&mut state, "8A");

    open_sunday(&mut state);

    assert!(!state.has_filters_on());
}

#[test]
fn opening_another_set_keeps_the_librarys_filters() {
    let mut state = beside_friday();
    state.open_area(Area::Library);
    wants_key(&mut state, "8A");

    open_sunday(&mut state);
    state.open_area(Area::Library);

    assert_eq!(shown(&state), [1, 5]);
}

// ── Beside a set ────────────────────────────────────────────────────────

#[test]
fn blending_keys_follow_the_selected_song() {
    let mut state = beside_friday();
    wants_blending_keys(&mut state);
    assert_eq!(shown(&state), [3, 5]);

    state.select_set_song(TrackId(2));
    answer_ranking(&mut state, &[(3, 90), (4, 80), (5, 70)]);

    assert_eq!(shown(&state), [4]);
}

#[test]
fn a_key_from_the_file_blends_and_is_marked_so() {
    let mut state = beside_friday();
    let mut from_file = listed(3, &[]);
    from_file.track.tags.key = Some("Em".into());
    with_tracks(
        &mut state,
        vec![in_key(1, "8A"), in_key(2, "3A"), from_file],
    );

    wants_blending_keys(&mut state);

    assert_eq!(shown(&state), [3]);
    assert!(state.key_blends(TrackId(3)));
}

#[test]
fn with_the_whole_library_blending_keys_narrow_nothing_until_there_is_a_song_again() {
    let mut state = beside_friday();
    wants_blending_keys(&mut state);

    state.choose_what_next(WhatNext::WholeLibrary);
    assert_eq!(shown(&state), [1, 2, 3, 4, 5]);
    assert!(!state.has_filters_on());

    state.choose_what_next(WhatNext::After);
    assert_eq!(shown(&state), [3, 5]);
}

#[test]
fn the_whole_library_is_narrowed_by_the_filters_in_its_own_order() {
    let mut state = beside_friday();
    state.choose_what_next(WhatNext::WholeLibrary);

    wants_key(&mut state, "8A");

    assert_eq!(shown(&state), [1, 5]);
}

#[test]
fn songs_between_two_are_narrowed_too() {
    let mut state = beside_friday();
    state.choose_what_next(WhatNext::Between);
    answer_ranking(&mut state, &[(3, 90), (4, 80), (5, 70)]);

    wants_key(&mut state, "3B");

    assert_eq!(shown(&state), [4]);
}

#[test]
fn not_in_another_set_leaves_out_only_songs_of_sets_that_are_not_open() {
    let mut state = beside_friday();
    let set = |id, songs: &[i64]| SetEntry {
        id: SetId(id),
        name: "A set".into(),
        folder: None,
        song_count: songs.len(),
        length_secs: 0.0,
        songs: songs.iter().map(|song| TrackId(*song)).collect(),
    };
    state
        .set
        .receive_entries(vec![set(1, &[1, 2]), set(2, &[2, 4])]);
    state.choose_what_next(WhatNext::WholeLibrary);

    state.change_filters(|filters| filters.not_in_a_set = true);

    assert_eq!(shown(&state), [1, 3, 5]);
}

#[test]
fn a_name_match_beside_a_set_is_listed_though_a_filter_hides_it() {
    let mut state = beside_friday();
    with_tracks(&mut state, vec![titled(3, "Orion", 20.0)]);
    state.change_filters(|filters| filters.intensity = IntensityLevel::new(9));

    state.type_query("orion".into());

    assert_eq!(named_songs(&state).len(), 1);
}

#[test]
fn a_name_match_in_the_library_is_hidden_by_a_filter() {
    let mut state = state();
    with_tracks(&mut state, vec![titled(3, "Orion", 20.0)]);
    state.change_filters(|filters| filters.intensity = IntensityLevel::new(9));

    state.type_query("orion".into());

    assert!(state.name_rows().is_empty());
}

// ── Searching ───────────────────────────────────────────────────────────

#[test]
fn a_filter_makes_the_search_rank_every_song() {
    let mut state = beside_friday();
    state.search_for("warm tribal drums".into());
    found(&mut state, &[3, 4]);
    assert_eq!(state.search().reach(), SearchReach::Closest);

    wants_key(&mut state, "8A");

    assert!(state.search().is_pending());
    assert_eq!(state.search().reach(), SearchReach::EverySong);
}

#[test]
fn a_passing_song_far_down_the_ranking_is_listed() {
    let mut state = state();
    let mut songs: Vec<_> = (1..400).map(|id| in_key(id, "3B")).collect();
    songs.push(in_key(400, "8A"));
    with_tracks(&mut state, songs);
    wants_key(&mut state, "8A");
    state.search_for("warm tribal drums".into());

    found(&mut state, &(1..=400).collect::<Vec<_>>());

    assert_eq!(state.search().reach(), SearchReach::EverySong);
    assert_eq!(shown(&state), [400]);
}

#[test]
fn another_filter_does_not_search_again() {
    let mut state = beside_friday();
    wants_blending_keys(&mut state);
    state.search_for("warm tribal drums".into());
    found(&mut state, &[5, 4, 3]);

    wants_key(&mut state, "9A");

    assert_eq!(shown(&state), [3]);
}

#[test]
fn clearing_the_filters_goes_back_to_the_closest_songs() {
    let mut state = beside_friday();
    wants_key(&mut state, "8A");
    state.search_for("warm tribal drums".into());
    found(&mut state, &[5, 4, 3]);

    state.clear_filters();

    assert!(state.search().is_pending());
    assert_eq!(state.search().reach(), SearchReach::Closest);
}

// ── Nothing passes ──────────────────────────────────────────────────────

#[test]
fn when_no_song_passes_the_filters_are_said_to_be_why() {
    let mut state = beside_friday();

    wants_key(&mut state, "12B");

    assert!(state.filters_hide_every_song());
    assert_eq!(state.nothing_listed(), "No song passes the filters.");
}

#[test]
fn the_filters_are_not_blamed_while_searching() {
    let mut state = beside_friday();
    wants_key(&mut state, "12B");

    state.search_for("warm tribal drums".into());

    assert!(!state.filters_hide_every_song());
}

// ── Tags that change ────────────────────────────────────────────────────

#[test]
fn a_renamed_tag_stays_chosen_in_both_places() {
    let mut state = beside_friday();
    state.change_filters(|filters| filters.tags.choose_personal("STILL"));
    state.open_area(Area::Library);
    state.change_filters(|filters| filters.tags.choose_personal("STILL"));

    state.apply(Event::TagRenamed {
        request: RequestId(1),
        from: "STILL".into(),
        to: "CALM".into(),
    });
    with_tracks(&mut state, vec![with_fit(listed(1, &[]), "CALM", 5)]);

    assert_eq!(shown(&state), [1]);
    assert!(state.set.filters().tags.has_personal("CALM"));
}

#[test]
fn a_deleted_tag_is_no_longer_chosen() {
    let mut state = beside_friday();
    state.change_filters(|filters| filters.tags.choose_personal("STILL"));

    state.apply(Event::TagDeleted {
        request: RequestId(1),
        tag: "STILL".into(),
        songs: 0,
    });

    assert!(!state.has_filters_on());
}

#[test]
fn a_sound_tag_no_longer_saved_is_no_longer_chosen() {
    let mut state = state();
    state.change_filters(|filters| {
        filters.tags.choose_sound("piano");
        filters.tags.choose_sound("strings");
    });

    state.sounds.awaiting_terms(RequestId(8));
    state.apply(Event::SoundTerms {
        request: RequestId(8),
        terms: vec![saved_sound("strings")],
    });

    assert!(!state.filters().tags.has_sound("piano"));
    assert!(state.filters().tags.has_sound("strings"));
}

#[test]
fn the_songs_are_listed_again_when_a_sound_tag_changes() {
    let mut state = state();
    with_tracks(&mut state, vec![listed(1, &[])]);
    state.change_filters(|filters| filters.tags.choose_sound("piano"));
    assert!(shown(&state).is_empty());
    let before = state.next_id;

    state.apply(Event::SoundChanged {
        request: RequestId(9),
    });
    let listing = (before + 1..=state.next_id)
        .map(RequestId)
        .find(|request| state.tracks.expects(*request));
    state.apply(Event::Tracks {
        request: listing.expect("the songs were not asked for again"),
        tracks: vec![sounding(listed(1, &[]), "piano")],
    });

    assert_eq!(shown(&state), [1]);
}

// ── Sorting beside a set ────────────────────────────────────────────────

#[test]
fn a_heading_sorts_the_songs_then_turns_them_round_then_restores_best_fit() {
    let mut state = beside_friday();

    state.sort_beside_set(TrackColumn::Key);
    assert_eq!(shown(&state), [4, 5, 3]);

    state.sort_beside_set(TrackColumn::Key);
    assert_eq!(shown(&state), [3, 5, 4]);

    state.sort_beside_set(TrackColumn::Key);
    assert_eq!(shown(&state), [3, 4, 5]);
}

#[test]
fn songs_alike_in_the_sorted_column_stay_best_fit_first_both_ways() {
    let mut state = beside_friday();

    state.sort_beside_set(TrackColumn::Tempo);
    assert_eq!(shown(&state), [3, 4, 5]);

    state.sort_beside_set(TrackColumn::Tempo);
    assert_eq!(shown(&state), [3, 4, 5]);
}

#[test]
fn fit_returns_to_best_fit_first() {
    let mut state = beside_friday();
    state.sort_beside_set(TrackColumn::Key);

    state.stop_sorting_beside_set();

    assert_eq!(shown(&state), [3, 4, 5]);
}

#[test]
fn opening_another_set_returns_to_the_usual_order() {
    let mut state = beside_friday();
    state.sort_beside_set(TrackColumn::Key);

    open_sunday(&mut state);

    assert_eq!(state.set_panel().listed_sorting(), None);
}

#[test]
fn sorting_beside_a_set_leaves_the_library_as_it_was() {
    let mut state = beside_friday();
    state.sort_beside_set(TrackColumn::Key);

    state.open_area(Area::Library);

    assert_eq!(shown(&state), [1, 2, 3, 4, 5]);
}

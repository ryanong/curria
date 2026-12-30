//! The state as a whole, and the states other tests start from.

use curria::catalog::TrackId;

use super::*;
use crate::playback::PlaybackEvent;
use crate::state::test_tracks::{listed, report_ranking};
use crate::workers::Event;

/// A state whose workers run on empty in-memory libraries. Their events
/// go unread, but the inbox stays open: a worker stops once it closes.
pub(super) fn state() -> LibraryState {
    let (events, inbox) = flume::unbounded();
    std::mem::forget(inbox);
    let library = || curria::Library::in_memory().unwrap();
    LibraryState::new(
        QueryWorker::spawn(library(), events.clone()),
        JobWorker::spawn(library(), events.clone()),
        UpdateWorker::spawn(
            library(),
            events.clone(),
            crate::workers::UpdateTiming::default(),
        ),
        GenreWriteWorker::spawn(library(), events.clone()),
        PlaybackWorker::spawn(events.clone(), Default::default()),
        ModelDownloadWorker::spawn(events),
    )
}

pub(super) fn with_tracks(state: &mut LibraryState, tracks: Vec<ListedTrack>) {
    state.tracks.awaiting(RequestId(1));
    state.apply(Event::Tracks {
        request: RequestId(1),
        tracks,
    });
}

/// A state with songs 1 to 4 and an open set of songs 1 and 2, song 1
/// selected.
pub(super) fn state_with_set() -> LibraryState {
    let mut state = state();
    with_tracks(&mut state, (1..=4).map(|id| listed(id, &[])).collect());
    let mut set = curria::sets::Set::new(curria::sets::SetId(1), "Friday");
    set.place(TrackId(1), curria::sets::Place::new(0, 0))
        .unwrap();
    set.place(TrackId(2), curria::sets::Place::new(0, 1))
        .unwrap();
    state.set.awaiting_for_test(RequestId(5));
    state.apply(Event::SetOpened {
        request: RequestId(5),
        entries: Vec::new(),
        folders: Vec::new(),
        set,
        names: Vec::new(),
    });
    state.open_area(Area::Set(curria::sets::SetId(1)));
    state.select_set_song(TrackId(1));
    state
}

pub(super) fn answer_ranking(state: &mut LibraryState, fits: &[(i64, u8)]) {
    let (request, key) = state.set.ranking_asked.expect("a ranking was asked for");
    let ranked = fits
        .iter()
        .map(|&(id, fit)| curria::sets::RankedSong {
            id: TrackId(id),
            fit,
        })
        .collect();
    state.apply(Event::NextSongsRanked {
        request,
        key,
        ranked,
    });
}

#[test]
fn choosing_between_asks_for_songs_to_go_between_the_selected_song_and_the_next() {
    let mut state = state_with_set();
    answer_ranking(&mut state, &[(3, 80), (4, 40)]);

    state.choose_what_next(WhatNext::Between);

    let (_, key) = state
        .set
        .ranking_asked
        .expect("a new ranking was asked for");
    assert_eq!(
        key,
        RankingKey {
            selected: TrackId(1),
            mode: curria::sets::NextMode::Between,
            next: Some(TrackId(2))
        }
    );
}

#[test]
fn suggestions_beside_the_set_come_best_fit_first_with_their_fit() {
    let mut state = state_with_set();

    answer_ranking(&mut state, &[(4, 90), (3, 60)]);

    let shown: Vec<_> = state
        .shown_tracks()
        .iter()
        .map(|l| l.track.id().0)
        .collect();
    assert_eq!(shown, [4, 3]);
    assert_eq!(state.suggestion_fit(TrackId(3)), Some(60));
}

#[test]
fn library_lists_every_song_whatever_is_selected_in_a_set() {
    let mut state = state_with_set();
    answer_ranking(&mut state, &[(4, 90)]);
    state.choose_intensity_level(curria::sets::IntensityLevel::new(3));

    state.open_area(Area::Library);

    assert_eq!(state.shown_tracks().len(), 4);
    assert!(!state.is_comparing());
}

#[test]
fn returning_to_a_set_brings_its_suggestions_back() {
    let mut state = state_with_set();
    answer_ranking(&mut state, &[(4, 90), (3, 60)]);
    state.open_area(Area::Library);

    state.open_area(Area::Set(curria::sets::SetId(1)));

    let shown: Vec<_> = state.shown_order().iter().map(|song| song.0).collect();
    assert_eq!(shown, [4, 3]);
}

#[test]
fn a_search_survives_visiting_another_area() {
    let mut state = state();
    with_tracks(&mut state, vec![listed(1, &[]), listed(2, &[])]);
    state.search.awaiting(RequestId(2), "dark".into());
    state.search.receive(
        RequestId(2),
        report_ranking(&state.tracks, &[2]),
        &state.tracks,
    );
    state.rebuild_shown();

    state.open_area(Area::Tags);
    state.open_area(Area::Library);

    let shown: Vec<_> = state
        .shown_tracks()
        .iter()
        .map(|listed| listed.track.id().0)
        .collect();
    assert_eq!(shown, vec![2]);
    assert_eq!(state.search().query(), "dark");
}

#[test]
fn a_song_keeps_playing_while_another_area_is_open() {
    let mut state = state();
    with_tracks(&mut state, vec![listed(1, &[])]);
    let path = "/music/1.mp3".to_string();
    state.play(TrackId(1), 0.0, SongOrder::default());
    state.apply(Event::Playback(PlaybackEvent::Started {
        path,
        duration_secs: Some(200.0),
        from_secs: 0.0,
    }));

    state.open_area(Area::Sources);

    assert!(state.player().is_playing());
}

#[test]
fn search_hits_are_shown_within_the_tag_filter() {
    let mut state = state();
    with_tracks(
        &mut state,
        vec![
            listed(1, &["techno"]),
            listed(2, &["house"]),
            listed(3, &["techno"]),
        ],
    );
    state.search.awaiting(RequestId(2), "dark".into());
    state.search.receive(
        RequestId(2),
        report_ranking(&state.tracks, &[2, 3, 1]),
        &state.tracks,
    );

    state.filter_by_label(Some("techno".into()));

    let shown: Vec<_> = state
        .shown_tracks()
        .iter()
        .map(|listed| listed.track.id().0)
        .collect();
    assert_eq!(shown, vec![3, 1]);
}

pub(super) fn titled(id: i64, title: &str, intensity: f32) -> ListedTrack {
    let mut song = listed(id, &[]);
    song.track.tags.title = Some(title.to_string());
    song.intensity = Some(curria::IntensityCurve::new(
        [intensity; curria::features::INTENSITY_PARTS],
    ));
    song
}

pub(super) fn named_songs(state: &LibraryState) -> Vec<&NamedSong> {
    state
        .name_rows()
        .iter()
        .filter_map(|row| match row {
            NameRow::Song(song) => Some(song.as_ref()),
            NameRow::Set(_) => None,
        })
        .collect()
}

#[test]
fn songs_are_found_by_name_before_any_sound_search() {
    let mut state = state();
    with_tracks(
        &mut state,
        vec![titled(1, "Orion II", 0.5), titled(2, "Dusk", 0.5)],
    );

    state.type_query("orion".into());

    let found: Vec<_> = named_songs(&state)
        .iter()
        .map(|song| song.listed.track.id())
        .collect();
    assert_eq!(found, [TrackId(1)]);
}

#[test]
fn typed_words_are_searched_by_sound_once_that_is_ready() {
    let mut state = state();
    state.apply(Event::SearchReady);
    state.type_query("sunday drums".into());

    state.search_typed_by_sound();

    assert!(state.search().is_pending());
}

#[test]
fn typed_words_are_not_searched_by_sound_before_that_is_ready() {
    let mut state = state();
    state.type_query("sunday drums".into());

    state.search_typed_by_sound();

    assert!(state.search().awaits_sounds());
}

#[test]
fn words_typed_too_early_are_searched_by_sound_when_that_becomes_ready() {
    let mut state = state();
    state.type_query("sunday drums".into());

    state.apply(Event::SearchReady);

    assert!(state.search().is_pending());
}

#[test]
fn choosing_name_changes_what_is_shown_without_searching_again() {
    let mut state = state();
    with_tracks(&mut state, vec![titled(1, "Sunday Drums", 0.5)]);
    state.search_for("sunday drums".into());

    state.choose_scope(Scope::Name);

    assert_eq!(state.search().scope(), Scope::Name);
    assert!(state.search().is_pending());
}

#[test]
fn a_name_match_beside_a_set_is_listed_though_it_does_not_fit() {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![
            titled(1, "Opening", 60.0),
            titled(2, "Next", 60.0),
            titled(3, "Orion II", 20.0),
        ],
    );
    state.open_area(Area::Set(curria::sets::SetId(1)));
    state.select_set_song(TrackId(1));
    state.choose_intensity_level(curria::sets::IntensityLevel::new(9));

    state.type_query("orion".into());

    let songs = named_songs(&state);
    assert_eq!(songs.len(), 1);
    assert_eq!(songs[0].direction, Some(curria::sets::Direction::Calmer));
}

#[test]
fn a_name_match_already_in_the_set_is_marked_with_its_place() {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![
            titled(1, "Opening", 0.5),
            titled(2, "Orion", 0.5),
            titled(3, "Dusk", 0.5),
        ],
    );
    state.open_area(Area::Set(curria::sets::SetId(1)));

    state.type_query("orion".into());

    assert_eq!(named_songs(&state)[0].song_in_set, Some(2));
}

fn shown_ids(state: &LibraryState) -> Vec<i64> {
    let mut ids: Vec<i64> = state
        .shown_tracks()
        .iter()
        .map(|listed| listed.track.id().0)
        .collect();
    ids.sort_unstable();
    ids
}

#[test]
fn the_librarys_filters_hide_nothing_beside_a_set() {
    let mut state = state_with_set();
    state.open_area(Area::Library);
    state.filter_songs(SongFilter::NotInASet);

    state.open_area(Area::Set(curria::sets::SetId(1)));
    state.select_set_song(TrackId(3));

    assert_eq!(shown_ids(&state), vec![1, 2, 3, 4]);
}

#[test]
fn name_matches_beside_a_set_ignore_the_librarys_filters() {
    let mut state = state_with_set();
    with_tracks(&mut state, vec![titled(3, "Orion", 50.0)]);
    state.open_area(Area::Library);
    state.filter_by_label(Some("techno".into()));

    state.open_area(Area::Set(curria::sets::SetId(1)));
    state.type_query("orion".into());

    assert_eq!(state.name_rows().len(), 1);
}

#[test]
fn the_librarys_filters_apply_again_back_in_the_library() {
    let mut state = state_with_set();
    state.open_area(Area::Library);
    state.filter_songs(SongFilter::NotInASet);
    state.open_area(Area::Set(curria::sets::SetId(1)));

    state.open_area(Area::Library);

    assert_eq!(shown_ids(&state), vec![3, 4]);
}

#[test]
fn a_search_within_a_tag_is_made_again_beside_a_set() {
    let mut state = state_with_set();
    state.open_area(Area::Library);
    state.filter_by_label(Some("techno".into()));
    state.search.awaiting(RequestId(900), "dark".into());
    let report = report_ranking(&state.tracks, &[]);
    state.search.receive(RequestId(900), report, &state.tracks);

    state.open_area(Area::Set(curria::sets::SetId(1)));

    assert!(state.search().is_pending());
}

//! What a personal tag's Songs and Suggestions tabs list, and in what order.

use curria::catalog::TrackId;
use curria::{ListedTrack, Suggestions};

use super::suggestion_list::{SuggestionList, SuggestionSource};
use super::test_tracks::{listed, with_fit, with_score, with_suggestion};
use super::tests::{state, with_tracks};
use super::{Answer, Area, LibraryState, NextStep, TagTab};
use crate::workers::{Event, RequestId};

const TAG: &str = "FLOWING";
const OTHER_TAG: &str = "STILL";

fn suggested(id: i64, score: f64) -> ListedTrack {
    with_score(with_suggestion(listed(id, &[]), TAG), TAG, score, false)
}

fn answered(id: i64, answer: Answer) -> ListedTrack {
    with_fit(listed(id, &[]), TAG, answer.fit())
}

fn state_with(tracks: Vec<ListedTrack>) -> LibraryState {
    let mut state = state();
    with_tracks(&mut state, tracks);
    state
}

fn showing_suggestions(tracks: Vec<ListedTrack>) -> LibraryState {
    let mut state = state_with(tracks);
    state.open_suggestions_of(TAG.into());
    state
}

fn shown(state: &LibraryState) -> Vec<i64> {
    state
        .songs_in_open_area()
        .iter()
        .map(|song| song.track.id().0)
        .collect()
}

/// The request for the closest songs the tab is waiting for.
fn closest_request(state: &LibraryState) -> RequestId {
    match state.open_suggestions().map(SuggestionList::source) {
        Some(SuggestionSource::FindingClosest(request)) => request,
        other => panic!("not looking for the closest songs: {other:?}"),
    }
}

fn closest_found(state: &mut LibraryState, request: RequestId, ids: &[i64]) {
    state.apply(Event::Suggestions {
        request,
        label: TAG.into(),
        suggestions: Suggestions {
            labeled_examples: 1,
            candidates: ids.iter().map(|&id| (TrackId(id), 0.9)).collect(),
        },
    });
}

// ── Songs ───────────────────────────────────────────────────────────────

#[test]
fn a_tag_opens_on_the_songs_that_have_it() {
    let mut state = state_with(vec![
        answered(1, Answer::Yes),
        answered(2, Answer::Partly),
        answered(3, Answer::No),
        suggested(4, 0.9),
    ]);

    state.open_area(Area::PersonalTag(TAG.into()));

    assert_eq!(state.tag_tab(), TagTab::Songs);
    assert_eq!(shown(&state), [1, 2]);
}

#[test]
fn a_suggestion_and_a_no_do_not_count_as_songs_of_the_tag() {
    let state = state_with(vec![
        answered(1, Answer::Yes),
        answered(2, Answer::No),
        suggested(3, 0.9),
    ]);

    assert_eq!(state.tracks().count_with(TAG), 1);
}

#[test]
fn another_tag_opens_on_songs() {
    let mut state = showing_suggestions(vec![suggested(1, 0.6)]);

    state.open_area(Area::PersonalTag(OTHER_TAG.into()));

    assert_eq!(state.tag_tab(), TagTab::Songs);
}

#[test]
fn returning_to_the_same_tag_keeps_its_tab() {
    let mut state = showing_suggestions(vec![suggested(1, 0.6)]);
    state.open_area(Area::Library);

    state.open_area(Area::PersonalTag(TAG.into()));

    assert_eq!(state.tag_tab(), TagTab::Suggestions);
    assert_eq!(shown(&state), [1]);
}

// ── Suggestions ─────────────────────────────────────────────────────────

#[test]
fn suggestions_list_the_least_sure_song_first() {
    let state = showing_suggestions(vec![suggested(1, 0.9), suggested(2, 0.52)]);

    assert_eq!(shown(&state), [2, 1]);
}

#[test]
fn an_answered_suggestion_keeps_its_place_and_shows_its_answer() {
    let mut state = showing_suggestions(vec![suggested(1, 0.55), suggested(2, 0.6)]);

    with_tracks(
        &mut state,
        vec![answered(1, Answer::Yes), suggested(2, 0.6)],
    );

    assert_eq!(shown(&state), [1, 2]);
    assert_eq!(state.answer_in_open_tag(TrackId(1)), Some(Answer::Yes));
    assert_eq!(state.songs_with_open_tag(), 1);
    assert_eq!(state.suggestions_for_open_tag(), 1);
}

#[test]
fn an_answer_shows_before_the_library_is_read_again() {
    let mut state = showing_suggestions(vec![suggested(1, 0.55)]);

    state.answer_suggested(TrackId(1), Answer::Partly);

    assert_eq!(state.answer_in_open_tag(TrackId(1)), Some(Answer::Partly));
}

#[test]
fn new_guesses_do_not_move_the_songs_listed() {
    let mut state = showing_suggestions(vec![suggested(1, 0.55), suggested(2, 0.6)]);

    with_tracks(
        &mut state,
        vec![suggested(1, 0.9), suggested(2, 0.6), suggested(3, 0.51)],
    );

    assert_eq!(shown(&state), [1, 2]);
}

#[test]
fn opening_suggestions_again_leaves_out_answered_songs() {
    let mut state = showing_suggestions(vec![suggested(1, 0.55), suggested(2, 0.6)]);
    with_tracks(&mut state, vec![answered(1, Answer::No), suggested(2, 0.6)]);

    state.open_tag_tab(TagTab::Songs);
    state.open_tag_tab(TagTab::Suggestions);

    assert_eq!(shown(&state), [2]);
}

#[test]
fn clicking_an_answer_leaves_the_selection_alone() {
    let mut state = showing_suggestions(vec![suggested(1, 0.55), suggested(2, 0.6)]);
    state.select_song(TrackId(2));

    state.answer_suggested(TrackId(1), Answer::Yes);

    assert_eq!(state.selected_id(), Some(TrackId(2)));
    assert!(state.player().loaded().is_none());
}

#[test]
fn the_down_arrow_follows_the_suggestions() {
    let mut state = showing_suggestions(vec![suggested(1, 0.9), suggested(2, 0.52)]);
    state.select_song(TrackId(2));

    state.select_listed_beside(true);

    assert_eq!(state.selected_id(), Some(TrackId(1)));
}

// ── Closest songs ───────────────────────────────────────────────────────

#[test]
fn a_tag_without_suggestions_lists_the_closest_songs_in_their_order() {
    let tracks = vec![answered(1, Answer::Yes), listed(2, &[]), listed(3, &[])];
    let mut state = showing_suggestions(tracks);
    let request = closest_request(&state);

    closest_found(&mut state, request, &[3, 2]);

    assert_eq!(shown(&state), [3, 2]);
    assert!(
        state
            .suggestions_note()
            .contains("cannot guess this tag yet")
    );
}

#[test]
fn closest_songs_that_arrive_for_another_tag_are_dropped() {
    let mut state = showing_suggestions(vec![listed(1, &[]), listed(2, &[])]);
    let late = closest_request(&state);
    state.open_suggestions_of(OTHER_TAG.into());

    closest_found(&mut state, late, &[1, 2]);

    assert!(shown(&state).is_empty());
}

#[test]
fn a_tag_with_nothing_to_compare_says_to_answer_yes_first() {
    let mut state = showing_suggestions(vec![listed(1, &[])]);
    let request = closest_request(&state);

    state.apply(Event::Error {
        request,
        error: anyhow::anyhow!("no examples"),
    });

    assert!(
        state
            .nothing_listed()
            .contains("Answer Yes to some songs first")
    );
    assert!(state.take_notices().is_empty());
}

#[test]
fn first_suggestions_take_the_place_of_closest_songs_not_answered_yet() {
    let mut state = showing_suggestions(vec![listed(1, &[]), listed(2, &[])]);
    let request = closest_request(&state);
    closest_found(&mut state, request, &[1]);

    with_tracks(&mut state, vec![listed(1, &[]), suggested(2, 0.6)]);

    assert_eq!(shown(&state), [2]);
}

#[test]
fn first_suggestions_wait_once_a_closest_song_is_answered() {
    let mut state = showing_suggestions(vec![listed(1, &[]), listed(2, &[])]);
    let request = closest_request(&state);
    closest_found(&mut state, request, &[1]);

    with_tracks(
        &mut state,
        vec![answered(1, Answer::Yes), suggested(2, 0.6)],
    );

    assert_eq!(shown(&state), [1]);
}

// ── Next steps ──────────────────────────────────────────────────────────

#[test]
fn answering_songs_is_named_without_a_number() {
    assert_eq!(NextStep::AnswerSongs.words(), "Answer songs");
}

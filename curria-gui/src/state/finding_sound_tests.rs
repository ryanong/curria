use curria::catalog::TrackId;
use curria::{AlikeSong, SoundSongs, UnusableName};

use super::*;
use crate::state::tests::state;

fn found(phrase: &str, likenesses: &[f32]) -> FoundSound {
    FoundSound::Songs(SoundSongs {
        phrase: phrase.into(),
        threshold: likenesses[0],
        songs: likenesses
            .iter()
            .zip(1..)
            .map(|(&likeness, id)| AlikeSong {
                track_id: TrackId(id),
                likeness,
                switch: None,
            })
            .collect(),
        unheard_with_sound: 0,
    })
}

/// The page for a new sound tag after describing "singing bowls".
fn describing_bowls() -> (LibraryState, RequestId) {
    let mut state = state();
    state.open_area(Area::Sounds);
    state.find_sound("singing bowls");
    let request = RequestId(state.next_id);
    (state, request)
}

fn trying_bowls() -> LibraryState {
    let (mut state, request) = describing_bowls();
    state.sound_found(request, found("singing bowls", &[0.9, 0.5, 0.4]));
    state
}

#[test]
fn the_button_and_the_line_agree_as_the_line_moves() {
    let mut state = trying_bowls();
    assert_eq!(state.keep_sound_line_words(), "Tag 1 song");

    state.move_sound_line_by_one(true);

    assert_eq!(state.keep_sound_line_words(), "Tag 2 songs");
}

#[test]
fn the_songs_of_an_older_phrase_are_dropped() {
    let (mut state, older) = describing_bowls();
    state.find_sound("acoustic guitar");

    state.sound_found(older, found("singing bowls", &[0.9]));

    assert!(state.sound_line().is_none());
    assert!(state.is_finding_sound());
}

#[test]
fn songs_found_after_leaving_the_page_are_dropped() {
    let (mut state, request) = describing_bowls();
    state.open_area(Area::Library);
    state.open_area(Area::Sounds);

    state.sound_found(request, found("singing bowls", &[0.9]));

    assert!(state.sound_line().is_none());
}

#[test]
fn a_refused_name_says_why_until_the_words_change() {
    let (mut state, request) = describing_bowls();

    state.sound_found(request, FoundSound::Unusable(UnusableName::Separator));
    assert_eq!(
        state.sound_problem(),
        Some("Describe the sound without commas, semicolons or slashes.")
    );

    state.sound_retyped();
    assert_eq!(state.sound_problem(), None);
}

#[test]
fn unreadable_words_are_said_to_be_so() {
    let (mut state, request) = describing_bowls();

    state.sound_found(request, FoundSound::UnreadableWords);

    assert_eq!(state.sound_problem(), Some(UNREADABLE));
}

#[test]
fn an_empty_description_finds_nothing() {
    let mut state = state();
    state.open_area(Area::Sounds);

    state.find_sound("  ");

    assert!(!state.is_finding_sound());
}

#[test]
fn the_line_stays_put_while_it_is_being_kept() {
    let mut state = trying_bowls();
    state.keep_sound_line();

    state.move_sound_line_by_one(true);

    assert_eq!(state.sound_line().unwrap().above(), 1);
}

#[test]
fn a_line_that_could_not_be_kept_can_be_kept_again() {
    let mut state = trying_bowls();
    state.keep_sound_line();
    let request = RequestId(state.next_id);

    state.sound_finder.failed(request);

    assert!(!state.is_keeping_sound_line());
    assert!(state.sound_line().is_some());
}

#[test]
fn suggestions_stay_when_a_description_is_given_up() {
    let mut state = trying_bowls();
    state.sound_finder.suggestions = Some(SuggestedSounds::default());

    state.leave_sound_line();

    assert!(state.suggested_sounds().is_some());
}

#[test]
fn the_page_says_when_no_song_has_been_listened_to() {
    let mut state = state();
    state.open_area(Area::Sounds);
    let unheard = SuggestedSounds {
        songs_heard: 0,
        ..SuggestedSounds::default()
    };

    state.sounds_suggested(RequestId(state.next_id), unheard);

    assert_eq!(state.why_no_sounds(), Some(NONE_HEARD));
}

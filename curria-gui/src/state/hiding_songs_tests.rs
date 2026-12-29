//! Where a hidden song is left out, and where it stays.

use curria::catalog::TrackId;
use curria::sets::SetId;
use curria::{ListedTrack, SoundSong};

use crate::playback::PlaybackEvent;
use crate::state::test_tracks::{by, hidden, hidden_at, listed, with_fit, with_suggestion};
use crate::state::tests::{state, state_with_set, with_tracks};
use crate::state::{Answer, Area, LibraryState, NameRow, Narrowing, Notice, SongOrder};
use crate::workers::{Event, RequestId};

const TAG: &str = "FLOWING";

fn state_with(tracks: Vec<ListedTrack>) -> LibraryState {
    let mut state = state();
    with_tracks(&mut state, tracks);
    state
}

fn yes(id: i64) -> ListedTrack {
    with_fit(listed(id, &[]), TAG, Answer::Yes.fit())
}

fn guessed(id: i64) -> ListedTrack {
    with_suggestion(listed(id, &[]), TAG)
}

fn ids(songs: &[ListedTrack]) -> Vec<i64> {
    songs.iter().map(|song| song.track.id().0).collect()
}

fn listed_in_open_area(state: &LibraryState) -> Vec<i64> {
    ids(&state.songs_in_open_area())
}

fn new_songs_arrive(state: &mut LibraryState, songs: Vec<ListedTrack>) {
    state.new_songs.awaiting(RequestId(2));
    state.apply(Event::Unrated {
        request: RequestId(2),
        songs,
    });
}

fn new_song_order(state: &LibraryState) -> Vec<i64> {
    state
        .new_songs()
        .order()
        .iter()
        .map(|song| song.0)
        .collect()
}

fn play(state: &mut LibraryState, id: i64, list: SongOrder) {
    state.play(TrackId(id), 0.0, list);
    state.apply(Event::Playback(PlaybackEvent::Started {
        path: format!("/music/{id}.mp3"),
        duration_secs: Some(200.0),
        from_secs: 0.0,
    }));
}

fn is_opening(state: &LibraryState, id: i64) -> bool {
    state.player().is_opening(&format!("/music/{id}.mp3"))
}

/// Songs 1 to 4, with 1 and 2 in the open set and 2 hidden.
fn state_with_hidden_song_in_set() -> LibraryState {
    let mut state = state_with_set();
    with_tracks(
        &mut state,
        vec![
            listed(1, &[]),
            hidden(by(listed(2, &[]), "Kora")),
            listed(3, &[]),
            listed(4, &[]),
        ],
    );
    state
}

// ── Library ─────────────────────────────────────────────────────────────

#[test]
fn the_library_neither_lists_nor_counts_a_hidden_song() {
    let state = state_with(vec![listed(1, &[]), hidden(listed(2, &[]))]);

    assert_eq!(ids(&state.shown_tracks()), [1]);
    assert_eq!(state.tracks().len(), 1);
    assert_eq!(state.tracks().summary(), "1 song · 0 hours");
}

#[test]
fn an_artists_songs_leave_out_a_hidden_one() {
    let mut state = state_with(vec![
        by(listed(1, &[]), "Kora"),
        hidden(by(listed(2, &[]), "Kora")),
    ]);

    state.go_to(Narrowing::Artist("Kora".into()), TrackId(1));

    assert_eq!(ids(&state.shown_tracks()), [1]);
    assert_eq!(state.tracks().narrowed_songs().unwrap().len(), 1);
}

#[test]
fn an_albums_songs_leave_out_a_hidden_one() {
    use crate::state::test_tracks::on_album;
    let on_wave = |id| on_album(by(listed(id, &[]), "Kora"), "Wave");
    let mut state = state_with(vec![on_wave(1), hidden(on_wave(2))]);

    let album = state.album_of(TrackId(1)).unwrap();
    state.go_to(album, TrackId(1));

    assert_eq!(ids(&state.shown_tracks()), [1]);
}

#[test]
fn a_hidden_song_is_not_found_by_name() {
    let mut state = state_with(vec![
        by(listed(1, &[]), "Kora"),
        hidden(by(listed(2, &[]), "Kora")),
    ]);

    state.type_query("kora".into());

    let found: Vec<i64> = state.name_order().iter().map(|song| song.0).collect();
    assert_eq!(found, [1]);
    assert!(matches!(state.name_rows(), [NameRow::Song(_)]));
}

#[test]
fn a_song_hidden_after_a_search_leaves_its_results() {
    use crate::state::test_tracks::report_ranking;
    let mut state = state_with(vec![listed(1, &[]), listed(2, &[])]);
    state.search.awaiting(RequestId(2), "dark".into());
    let report = report_ranking(&state.tracks, &[2, 1]);
    state.apply(Event::SearchResults {
        request: RequestId(2),
        report,
    });

    with_tracks(&mut state, vec![listed(1, &[]), hidden(listed(2, &[]))]);

    assert_eq!(ids(&state.shown_tracks()), [1]);
}

// ── Tags ────────────────────────────────────────────────────────────────

#[test]
fn a_personal_tags_songs_leave_out_a_hidden_one() {
    let mut state = state_with(vec![yes(1), hidden(yes(2))]);

    state.open_area(Area::PersonalTag(TAG.into()));

    assert_eq!(listed_in_open_area(&state), [1]);
    assert_eq!(state.songs_with_open_tag(), 1);
}

#[test]
fn a_personal_tags_suggestions_leave_out_a_hidden_song() {
    let mut state = state_with(vec![guessed(1), hidden(guessed(2))]);

    state.open_suggestions_of(TAG.into());

    assert_eq!(listed_in_open_area(&state), [1]);
    assert_eq!(state.suggestions_for_open_tag(), 1);
}

#[test]
fn a_suggestion_hidden_while_its_tab_is_open_leaves_it() {
    let mut state = state_with(vec![guessed(1), guessed(2)]);
    state.open_suggestions_of(TAG.into());

    with_tracks(&mut state, vec![guessed(1), hidden(guessed(2))]);

    assert_eq!(listed_in_open_area(&state), [1]);
    assert_eq!(state.suggestions_for_open_tag(), 1);
}

#[test]
fn a_hidden_songs_answer_still_speaks_for_its_copy() {
    let mut copy = guessed(1);
    copy.track.tags.title = Some("Love Song".into());
    let mut answered = yes(2);
    answered.track.tags.title = Some("Love Song".into());
    let mut state = state_with(vec![copy, hidden(answered)]);

    state.open_area(Area::PersonalTag(TAG.into()));

    assert_eq!(state.suggestions_for_open_tag(), 0);
}

#[test]
fn a_sound_tags_songs_leave_out_a_hidden_one() {
    let mut state = state_with(vec![listed(1, &[]), hidden(listed(2, &[]))]);
    state.open_area(Area::SoundTag("piano".into()));
    let alike = |id| SoundSong {
        track_id: TrackId(id),
        likeness: 0.4,
        has_sound: true,
        alike_enough: true,
        switched: false,
    };
    state.sounds.open(RequestId(3), "piano".into());

    state.apply(Event::SoundSongs {
        request: RequestId(3),
        songs: vec![alike(1), alike(2)],
    });

    assert_eq!(listed_in_open_area(&state), [1]);
}

#[test]
fn a_tag_counts_the_songs_listed_but_is_judged_by_hidden_ones_too() {
    let mut state = state_with(vec![yes(1), hidden(yes(2))]);
    state.tag_colours.know(vec![TAG.into()]);

    let standings = state.tag_standings();

    assert_eq!(standings[0].songs.clear, 1);
    assert!(standings[0].reason.starts_with("2 of"));
}

// ── New songs ───────────────────────────────────────────────────────────

#[test]
fn a_song_hidden_since_new_songs_were_listed_leaves_them() {
    let mut state = state_with(vec![guessed(1), guessed(2)]);
    new_songs_arrive(&mut state, vec![guessed(1), guessed(2)]);

    with_tracks(&mut state, vec![guessed(1), hidden(guessed(2))]);
    new_songs_arrive(&mut state, vec![guessed(1)]);

    assert_eq!(new_song_order(&state), [1]);
    assert_eq!(state.new_songs().waiting(), 1);
}

#[test]
fn confirm_all_guesses_passes_over_a_hidden_song() {
    let mut state = state_with(vec![guessed(1), hidden(guessed(2))]);
    state.tag_colours.know(vec![TAG.into()]);
    new_songs_arrive(&mut state, vec![guessed(1)]);

    state.confirm_all_guesses();

    assert_eq!(state.new_songs().progress(), "1 of 1 confirmed");
}

// ── Hiding ──────────────────────────────────────────────────────────────

#[test]
fn hiding_a_song_says_which_and_offers_it_back() {
    let mut love_song = listed(1, &[]);
    love_song.track.tags.title = Some("Love Song".into());
    let mut state = state_with(vec![love_song]);

    state.apply(Event::SongHidden {
        request: RequestId(9),
        song: TrackId(1),
    });

    let expected = Notice::Hidden {
        message: "Hid Love Song".into(),
        song: TrackId(1),
    };
    assert_eq!(state.take_notices(), [expected]);
}

#[test]
fn a_song_hidden_while_selected_is_no_longer_selected() {
    let mut state = state_with(vec![listed(1, &[])]);
    state.select_song(TrackId(1));

    state.apply(Event::SongHidden {
        request: RequestId(9),
        song: TrackId(1),
    });

    assert_eq!(state.selected_id(), None);
}

#[test]
fn hidden_songs_are_listed_latest_first() {
    let state = state_with(vec![
        hidden_at(listed(1, &[]), "2026-12-28 10:00:00.000"),
        hidden_at(listed(2, &[]), "2026-12-29 10:00:00.000"),
        listed(3, &[]),
    ]);

    let order: Vec<i64> = state.hidden_order().iter().map(|song| song.0).collect();
    assert_eq!(order, [2, 1]);
}

// ── Playing ─────────────────────────────────────────────────────────────

#[test]
fn next_passes_over_a_song_hidden_since_the_list_was_shown() {
    let mut state = state_with(vec![listed(1, &[]), listed(2, &[]), listed(3, &[])]);
    let library = state.shown_order();
    play(&mut state, 1, library);
    with_tracks(
        &mut state,
        vec![listed(1, &[]), hidden(listed(2, &[])), listed(3, &[])],
    );

    state.play_next_song();

    assert!(is_opening(&state, 3));
}

#[test]
fn next_from_a_hidden_song_follows_the_hidden_songs() {
    let mut state = state_with(vec![
        hidden_at(listed(1, &[]), "2026-12-28 10:00:00.000"),
        hidden_at(listed(2, &[]), "2026-12-29 10:00:00.000"),
    ]);
    let hidden_songs = state.hidden_order();
    play(&mut state, 2, hidden_songs);

    state.play_next_song();

    assert!(is_opening(&state, 1));
}

// ── In a set ────────────────────────────────────────────────────────────

#[test]
fn a_hidden_song_keeps_its_place_in_a_set_marked_hidden() {
    let state = state_with_hidden_song_in_set();

    let view = state.set_view().unwrap();

    let song = &view.sections[0].songs[1];
    assert_eq!(song.id, TrackId(2));
    assert!(song.is_hidden());
    assert_eq!(song.artist_line(), "Hidden · Kora");
}

#[test]
fn a_hidden_song_counts_in_the_length_of_its_set() {
    let mut song = hidden(listed(2, &[]));
    song.track.source.duration_secs = Some(600.0);
    let mut state = state_with_set();
    with_tracks(&mut state, vec![listed(1, &[]), song]);

    let view = state.set_view().unwrap();

    assert_eq!(view.sections[0].count_and_minutes(), "2 songs · 10 min");
}

#[test]
fn a_hidden_song_plays_with_its_set() {
    let mut state = state_with_hidden_song_in_set();
    let set = state.set_order();
    play(&mut state, 1, set);

    state.play_next_song();

    assert!(is_opening(&state, 2));
}

#[test]
fn a_song_hidden_while_its_set_plays_still_plays() {
    let mut state = state_with_set();
    let set = state.set_order();
    play(&mut state, 1, set);
    state.open_area(Area::Library);
    with_tracks(&mut state, vec![listed(1, &[]), hidden(listed(2, &[]))]);

    state.play_next_song();

    assert!(is_opening(&state, 2));
}

#[test]
fn a_hidden_song_selected_in_a_set_stays_selected() {
    let mut state = state_with_set();
    state.open_area(Area::Set(SetId(1)));
    state.select_set_song(TrackId(2));

    state.apply(Event::SongHidden {
        request: RequestId(9),
        song: TrackId(2),
    });

    assert_eq!(state.set_panel().selected(), Some(TrackId(2)));
}

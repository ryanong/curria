use super::*;
use crate::state::test_tracks::{listed, with_fit, with_suggestion};

const SAVING: RequestId = RequestId(100);
const SAVING_AGAIN: RequestId = RequestId(101);
const UNDOING: RequestId = RequestId(102);

fn known() -> Vec<String> {
    vec!["STILL".into(), "FLOWING".into()]
}

fn suggested(id: i64) -> ListedTrack {
    with_suggestion(listed(id, &[]), "STILL")
}

fn library_of(tracks: Vec<ListedTrack>) -> TrackList {
    let mut library = TrackList::default();
    library.awaiting(RequestId(1));
    library.receive(RequestId(1), tracks);
    library
}

/// The library's tracks, of which those without any rating are new songs.
fn receive(queue: &mut NewSongs, tracks: Vec<ListedTrack>, reviewing: bool) {
    let is_unrated = |track: &&ListedTrack| track.labels.iter().all(|label| label.fit.is_none());
    let unrated = tracks.iter().filter(is_unrated).cloned().collect();
    queue.awaiting(RequestId(1));
    queue.receive(RequestId(1), unrated, &library_of(tracks), reviewing);
}

fn queue_of(songs: Vec<ListedTrack>) -> NewSongs {
    let mut queue = NewSongs::default();
    receive(&mut queue, songs, true);
    queue
}

fn order(queue: &NewSongs) -> Vec<i64> {
    queue.songs().iter().map(|song| song.id().0).collect()
}

fn open(queue: &NewSongs) -> Option<i64> {
    queue.open().map(|song| song.id().0)
}

/// Confirm the open song and go on to the next, as Enter does.
fn confirm_open(queue: &mut NewSongs) {
    let id = queue.open().unwrap().id();
    queue.confirm(id, &known(), SAVING);
    queue.open_next_waiting();
}

#[test]
fn the_newest_song_is_first_and_open() {
    let queue = queue_of(vec![suggested(1), suggested(2)]);

    assert_eq!(order(&queue), [2, 1]);
    assert_eq!(open(&queue), Some(2));
}

#[test]
fn opening_another_song_leaves_the_order_alone() {
    let mut queue = queue_of(vec![suggested(3), suggested(2), suggested(1)]);

    queue.open_song(TrackId(1));

    assert_eq!(order(&queue), [3, 2, 1]);
    assert_eq!(open(&queue), Some(1));
}

#[test]
fn a_confirmed_song_stays_in_its_place_and_no_longer_waits() {
    let mut queue = queue_of(vec![suggested(3), suggested(2), suggested(1)]);

    confirm_open(&mut queue);
    receive(
        &mut queue,
        vec![
            with_fit(listed(3, &[]), "STILL", 5),
            suggested(2),
            suggested(1),
        ],
        true,
    );

    assert_eq!(order(&queue), [3, 2, 1]);
    assert_eq!(queue.songs()[0].standing(), Standing::Confirmed);
    assert_eq!(queue.waiting(), 2);
    assert_eq!(open(&queue), Some(2));
}

#[test]
fn confirming_rates_every_tag() {
    let mut queue = queue_of(vec![suggested(1)]);

    let to_save = queue.confirm(TrackId(1), &known(), SAVING).unwrap();

    let fits: Vec<_> = to_save
        .ratings
        .iter()
        .map(|(tag, fit)| (tag.as_str(), fit.value()))
        .collect();
    assert_eq!(fits, [("STILL", 5), ("FLOWING", 1)]);
}

#[test]
fn a_skipped_song_stays_in_place_unrated_and_does_not_come_up_again() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);

    queue.skip();
    assert_eq!(open(&queue), Some(1));
    confirm_open(&mut queue);

    assert_eq!(open(&queue), None);
    assert_eq!(order(&queue), [2, 1]);
    assert_eq!(queue.waiting(), 1);
}

#[test]
fn a_song_left_behind_comes_up_after_the_last_one() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);
    queue.go_to_next();

    confirm_open(&mut queue);

    assert_eq!(open(&queue), Some(2));
}

#[test]
fn the_last_song_can_be_gone_back_to_once_none_is_open() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);
    confirm_open(&mut queue);
    confirm_open(&mut queue);

    queue.go_to_previous();

    assert_eq!(open(&queue), Some(1));
}

#[test]
fn an_earlier_answer_is_cleared_without_touching_later_ones() {
    let mut queue = queue_of(vec![suggested(3), suggested(2), suggested(1)]);
    confirm_open(&mut queue);
    confirm_open(&mut queue);
    queue.open_song(TrackId(3));

    let (withdrawn, _) = queue.clear(UNDOING).unwrap();

    assert_eq!(withdrawn, TrackId(3));
    assert_eq!(open(&queue), Some(3));
    let standings: Vec<_> = queue.songs().iter().map(ReviewedSong::standing).collect();
    assert_eq!(
        standings,
        [Standing::Waiting, Standing::Confirmed, Standing::Waiting]
    );
}

#[test]
fn nothing_is_open_once_every_song_is_confirmed() {
    let mut queue = queue_of(vec![suggested(1)]);

    confirm_open(&mut queue);

    assert_eq!(open(&queue), None);
    assert_eq!(order(&queue), [1]);
}

#[test]
fn undoing_opens_the_song_again_as_it_was_filled_in() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);
    queue.step_tag("STILL");
    confirm_open(&mut queue);

    queue.undo(UNDOING);

    assert_eq!(open(&queue), Some(2));
    assert_eq!(queue.open().unwrap().answer_for("STILL"), Answer::Partly);
    assert_eq!(queue.waiting(), 2);
}

#[test]
fn undoing_a_song_confirmed_from_the_list_leaves_the_open_song_open() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);
    queue.confirm(TrackId(1), &known(), SAVING);

    queue.undo(UNDOING);

    assert_eq!(open(&queue), Some(2));
    assert_eq!(queue.waiting(), 2);
}

#[test]
fn confirming_a_changed_song_again_replaces_its_confirmation() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);
    confirm_open(&mut queue);
    queue.open_song(TrackId(2));
    queue.step_tag("STILL");

    let to_save = queue.confirm(TrackId(2), &known(), SAVING_AGAIN).unwrap();

    assert_eq!(to_save.withdrawn, known());
    queue.undo(UNDOING);
    assert!(queue.last_confirmed().is_none());
    assert_eq!(queue.waiting(), 2);
}

#[test]
fn a_confirmed_song_with_no_change_is_not_saved_again() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);
    confirm_open(&mut queue);
    queue.open_song(TrackId(2));

    assert!(queue.confirm(TrackId(2), &known(), SAVING_AGAIN).is_none());
}

#[test]
fn a_song_without_suggestions_can_be_confirmed_only_when_it_is_open() {
    let mut queue = queue_of(vec![suggested(2), listed(1, &[])]);
    assert!(queue.confirm(TrackId(1), &known(), SAVING).is_none());

    queue.open_song(TrackId(1));

    assert!(queue.confirm(TrackId(1), &known(), SAVING).is_some());
}

#[test]
fn nothing_is_confirmed_before_there_are_tags() {
    let mut queue = queue_of(vec![listed(1, &[])]);

    assert!(queue.confirm(TrackId(1), &[], SAVING).is_none());
}

#[test]
fn songs_added_later_come_first_and_leave_the_open_song_open() {
    let mut queue = queue_of(vec![suggested(1)]);

    receive(&mut queue, vec![suggested(2), suggested(1)], true);

    assert_eq!(order(&queue), [2, 1]);
    assert_eq!(open(&queue), Some(1));
}

#[test]
fn a_song_rated_elsewhere_stays_with_the_answers_given_there() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);

    receive(
        &mut queue,
        vec![suggested(2), with_fit(listed(1, &[]), "FLOWING", 3)],
        true,
    );

    let rated = &queue.songs()[1];
    assert_eq!(rated.standing(), Standing::RatedElsewhere);
    assert_eq!(rated.summary(&known()), "partly FLOWING");
    assert_eq!(queue.waiting(), 1);
}

#[test]
fn a_song_gone_from_the_library_leaves_the_list() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);

    receive(&mut queue, vec![suggested(2)], true);

    assert_eq!(order(&queue), [2]);
}

#[test]
fn a_background_update_leaves_the_open_song_alone_and_refreshes_the_rest() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);

    receive(
        &mut queue,
        vec![
            with_suggestion(listed(2, &[]), "FLOWING"),
            with_suggestion(listed(1, &[]), "FLOWING"),
        ],
        true,
    );

    let summaries: Vec<_> = queue.songs().iter().map(|s| s.summary(&known())).collect();
    assert_eq!(summaries, ["STILL", "FLOWING"]);
}

#[test]
fn a_list_asked_for_before_confirming_does_not_undo_it_on_screen() {
    let mut queue = queue_of(vec![suggested(1)]);
    queue.awaiting(RequestId(2));
    confirm_open(&mut queue);

    let library = library_of(vec![suggested(1)]);
    queue.receive(RequestId(2), vec![suggested(1)], &library, true);

    assert_eq!(queue.waiting(), 0);
}

#[test]
fn a_song_that_could_not_be_saved_waits_again() {
    let mut queue = queue_of(vec![suggested(2), suggested(1)]);
    confirm_open(&mut queue);

    assert!(queue.failed(SAVING));

    assert_eq!(queue.waiting(), 2);
    assert!(queue.last_confirmed().is_none());
}

#[test]
fn a_confirmation_cannot_be_undone_once_the_song_is_rated_elsewhere() {
    let mut queue = queue_of(vec![suggested(1)]);
    confirm_open(&mut queue);

    queue.rated_elsewhere(TrackId(1));

    assert!(queue.last_confirmed().is_none());
}

#[test]
fn a_created_tag_comes_after_the_others_and_is_yes_on_the_open_song() {
    let mut queue = queue_of(vec![listed(2, &[]), listed(1, &[])]);

    queue.create_tag(&known(), " CHAOS ");

    assert_eq!(queue.tags(&known()), ["STILL", "FLOWING", "CHAOS"]);
    assert_eq!(queue.open().unwrap().answer_for("CHAOS"), Answer::Yes);
    assert_eq!(queue.songs()[1].answer_for("CHAOS"), Answer::No);
}

#[test]
fn creating_a_tag_that_exists_uses_the_existing_one() {
    let mut queue = queue_of(vec![listed(1, &[])]);

    queue.create_tag(&known(), "still");

    assert_eq!(queue.tags(&known()), known());
    assert_eq!(queue.open().unwrap().answer_for("STILL"), Answer::Yes);
}

#[test]
fn progress_counts_the_confirmed_of_all() {
    let mut queue = queue_of(vec![suggested(1), suggested(2), suggested(3)]);

    confirm_open(&mut queue);

    assert_eq!(queue.progress(), "1 of 3 confirmed");
}

#[test]
fn only_songs_neither_confirmed_nor_skipped_are_waiting() {
    let mut queue = queue_of(vec![suggested(1), suggested(2), suggested(3)]);
    confirm_open(&mut queue);
    queue.skip();

    let waiting: Vec<i64> = queue.waiting_ids().iter().map(|id| id.0).collect();

    assert_eq!(waiting, [1]);
}

#[test]
fn confirming_every_waiting_song_leaves_skipped_ones_unrated() {
    let mut queue = queue_of(vec![suggested(1), suggested(2), suggested(3)]);
    queue.skip();

    for id in queue.waiting_ids() {
        queue.confirm(id, &known(), SAVING);
    }

    assert_eq!(queue.progress(), "2 of 3 confirmed");
    assert_eq!(queue.waiting(), 1);
}

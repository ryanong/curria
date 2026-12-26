//! Songs with no rating yet: which they are, and rating one for every tag at once.

use curria::Library;
use curria::catalog::{Fit, TrackId, TrackMetadata};

fn add_song(library: &Library, name: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        title: Some(name.to_string()),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

fn fit(value: u8) -> Fit {
    Fit::new(value).unwrap()
}

fn unrated(library: &Library) -> Vec<TrackId> {
    let songs = library.list_tracks().unrated().unwrap();
    songs.iter().map(|song| song.track.id()).collect()
}

#[test]
fn a_song_with_only_suggestions_is_unrated_and_comes_with_them() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "suggested");
    library.labels().suggest(song, "STILL").unwrap();

    let songs = library.list_tracks().unrated().unwrap();

    assert_eq!(songs[0].track.id(), song);
    assert_eq!(songs[0].labels[0].name, "STILL");
}

#[test]
fn a_song_with_a_rating_is_left_out_even_when_the_rating_is_no() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "rated");
    library.labels().assign(song, "STILL", fit(1)).unwrap();

    assert_eq!(unrated(&library), []);
}

#[test]
fn songs_with_nothing_at_all_are_unrated_newest_first() {
    let library = Library::in_memory().unwrap();
    let older = add_song(&library, "older");
    let newer = add_song(&library, "newer");

    assert_eq!(unrated(&library), [newer, older]);
}

#[test]
fn ratings_are_saved_together() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "song");
    let ratings = [
        ("STILL".to_string(), fit(5)),
        ("FLOWING".to_string(), fit(1)),
    ];

    library.labels().rate_together(song, &ratings).unwrap();

    let labels = library.labels().labels_for(song).unwrap();
    let saved: Vec<_> = labels.iter().map(|l| (l.name.as_str(), l.fit)).collect();
    assert_eq!(saved, [("FLOWING", Some(fit(1))), ("STILL", Some(fit(5)))]);
}

#[test]
fn when_one_rating_cannot_be_saved_none_are() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "song");
    library
        .db()
        .conn()
        .execute_batch(
            "CREATE TRIGGER refuse BEFORE INSERT ON track_labels WHEN NEW.label = 'FLOWING'
             BEGIN SELECT RAISE(ABORT, 'refused'); END",
        )
        .unwrap();
    let ratings = [
        ("STILL".to_string(), fit(5)),
        ("FLOWING".to_string(), fit(1)),
    ];

    let result = library.labels().rate_together(song, &ratings);

    assert!(result.is_err());
    assert_eq!(library.labels().labels_for(song).unwrap(), []);
}

#[test]
fn undoing_ratings_brings_back_the_suggestions() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "song");
    library.labels().suggest(song, "STILL").unwrap();
    let before = library.labels().labels_for(song).unwrap();
    let ratings = [
        ("STILL".to_string(), fit(1)),
        ("FLOWING".to_string(), fit(5)),
    ];
    library.labels().rate_together(song, &ratings).unwrap();

    library
        .labels()
        .undo_ratings(song, &["STILL".to_string(), "FLOWING".to_string()])
        .unwrap();

    assert_eq!(unrated(&library), [song]);
    let after = library.labels().labels_for(song).unwrap();
    assert_eq!(after[0].name, before[0].name);
    assert_eq!((after.len(), after[0].fit), (1, None));
}

#[test]
fn rating_and_undoing_twice_leaves_the_tag_open_to_suggestions() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "song");
    let labels = library.labels();
    labels.assign(song, "STILL", fit(5)).unwrap();
    labels.undo_rating(song, "STILL").unwrap();
    labels.assign(song, "STILL", fit(1)).unwrap();

    labels.undo_rating(song, "STILL").unwrap();

    assert!(labels.suggest(song, "STILL").unwrap());
}

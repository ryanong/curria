//! The tags and sets used latest, for adding a song to one.

mod support;

use curria::Library;
use curria::catalog::TrackId;
use curria::sets::SetId;
use support::{fit, sample_metadata, test_library};

fn add_song(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&sample_metadata(path))
        .unwrap()
}

/// Stand in for time passing since everything stored so far.
fn backdate(library: &Library, statement: &str) {
    library.db().conn().execute(statement, []).unwrap();
}

fn set_changed_on(library: &Library, name: &str, day: &str) -> SetId {
    let set = library.create_set(name, None).unwrap().id;
    backdate(
        library,
        &format!("UPDATE sets SET updated_at = '{day}' WHERE id = {}", set.0),
    );
    set
}

#[test]
fn saving_a_set_makes_it_the_one_changed_latest() {
    let library = test_library();
    let friday = set_changed_on(&library, "Friday", "2026-12-01 10:00:00");
    let sunday = set_changed_on(&library, "Sunday", "2026-12-02 10:00:00");
    let mut set = library.sets().open(friday).unwrap();
    set.rename("Friday night").unwrap();

    library.save_set(&set).unwrap();

    assert_eq!(library.used_latest().unwrap().sets, [friday, sunday]);
}

#[test]
fn the_personal_tag_the_user_rated_latest_comes_first() {
    let library = test_library();
    let song = add_song(&library, "/music/a.mp3");
    library.labels().assign(song, "STILL", fit(5)).unwrap();
    library.labels().assign(song, "FLOWING", fit(5)).unwrap();
    backdate(
        &library,
        "UPDATE label_events SET at = '2026-12-01 10:00:00'",
    );

    library.labels().rate(song, "STILL", fit(1)).unwrap();

    let tags = library.used_latest().unwrap().personal_tags;
    assert_eq!(tags, ["STILL", "FLOWING"]);
}

#[test]
fn ratings_from_playlists_and_genres_do_not_count_as_use() {
    let library = test_library();
    let song = add_song(&library, "/music/a.mp3");
    library.labels().assign(song, "STILL", fit(5)).unwrap();
    backdate(
        &library,
        "UPDATE label_events SET at = '2026-12-01 10:00:00'",
    );

    library.labels().seed(song, "FLOWING").unwrap();
    library.labels().hold_membership(song, "CHAOS").unwrap();

    let tags = library.used_latest().unwrap().personal_tags;
    assert_eq!(tags[0], "STILL");
}

#[test]
fn a_sound_tag_counts_from_its_latest_switch_or_when_it_was_saved() {
    let library = test_library();
    let song = add_song(&library, "/music/a.mp3");
    library
        .sound_tags()
        .cache_term_embeddings(&|_| Ok(vec![1.0, 0.0]))
        .unwrap();
    library.sound_tags().save("piano").unwrap();
    library.sound_tags().save("tribal drums").unwrap();
    backdate(
        &library,
        "UPDATE sound_tags SET saved_at = '2026-12-01 10:00:00'",
    );
    let saved_order = library.used_latest().unwrap().sound_tags;

    library.sound_tags().switch("piano", song, true).unwrap();

    assert_eq!(saved_order, ["tribal drums", "piano"]);
    assert_eq!(
        library.used_latest().unwrap().sound_tags,
        ["piano", "tribal drums"]
    );
}

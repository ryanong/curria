//! Journeys: kept as they are edited, and in a library from before them.

use curria::catalog::home::HomeLibrary;
use curria::catalog::home::playlist_files::PlaylistFileHome;
use curria::catalog::{TrackId, TrackMetadata};
use curria::journeys::Place;
use curria::{HomeLocation, Library};

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            ..Default::default()
        })
        .unwrap()
}

fn temp_db(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("curria-{name}-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn a_moved_song_is_in_its_new_place_after_reopening() {
    let path = temp_db("journey-reopen");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let a = add_track(&library, "/music/a.mp3");
    let b = add_track(&library, "/music/b.mp3");
    let mut journey = library.journeys().create("Friday").unwrap();
    journey.place(a, Place::new(0, 0)).unwrap();
    journey.place(b, Place::new(0, 1)).unwrap();
    library.save_journey(&journey).unwrap();
    journey.place(b, Place::new(2, 0)).unwrap();
    library.save_journey(&journey).unwrap();
    drop(library);

    let reopened = Library::open_with(&path, Default::default()).unwrap();
    let stored = reopened.journeys().open(journey.id).unwrap();

    assert_eq!(stored, journey);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn journeys_are_listed_by_name_oldest_first() {
    let library = Library::in_memory().unwrap();
    library.journeys().create("Friday").unwrap();
    library.journeys().create("Sunday").unwrap();

    let names: Vec<_> = library
        .journeys()
        .list()
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();

    assert_eq!(names, ["Friday", "Sunday"]);
}

#[test]
fn a_deleted_journey_is_gone_and_its_songs_stay_in_the_library() {
    let library = Library::in_memory().unwrap();
    let a = add_track(&library, "/music/a.mp3");
    let mut journey = library.journeys().create("Friday").unwrap();
    journey.place(a, Place::new(0, 0)).unwrap();
    library.save_journey(&journey).unwrap();

    library.journeys().delete(journey.id).unwrap();

    assert!(library.journeys().list().unwrap().is_empty());
    assert!(library.journeys().open(journey.id).is_err());
    let tracks: i64 = library
        .db()
        .conn()
        .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
        .unwrap();
    assert_eq!(tracks, 1);
}

#[test]
fn a_library_from_before_journeys_opens_with_none() {
    let path = temp_db("before-journeys");
    let library = Library::open_with(&path, Default::default()).unwrap();
    library
        .db()
        .conn()
        .execute_batch(
            "DROP TABLE journey_songs; DROP TABLE journey_sections; DROP TABLE journeys;",
        )
        .unwrap();
    drop(library);

    let upgraded = Library::open_with(&path, Default::default()).unwrap();

    assert!(upgraded.journeys().list().unwrap().is_empty());
    let _ = std::fs::remove_file(&path);
}

/// A library whose home is a folder of songs `a`..`d` and playlist files.
fn library_at_home(name: &str) -> (std::path::PathBuf, Library) {
    let root = temp_db(name).with_extension("home");
    for folder in ["Music", "Playlists"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    for song in ["a", "b", "c", "d"] {
        std::fs::write(root.join(format!("Music/{song}.mp3")), "").unwrap();
    }
    let library = Library::in_memory().unwrap();
    let home = HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    };
    library.choose_home().run(&home).unwrap();
    library.sync().run().unwrap();
    (root, library)
}

fn song(library: &Library, name: &str) -> TrackId {
    let home_id = format!("{name}.mp3");
    library
        .catalog()
        .track_id_for_home_id(&home_id)
        .unwrap()
        .unwrap()
}

/// The playlist's songs as the home reads them back.
fn members(root: &std::path::Path, playlist: &str) -> Vec<String> {
    let home = PlaylistFileHome::new(root.join("Music"), root.join("Playlists"));
    let snapshot = home.read().unwrap();
    let node = snapshot.playlists.iter().find(|p| p.name == playlist);
    let members = &node.expect("no such playlist").members;
    members.iter().map(|member| member.0.clone()).collect()
}

#[test]
fn a_sent_journey_becomes_a_playlist_in_journey_order_across_sections() {
    let (root, library) = library_at_home("send-order");
    let mut journey = library.journeys().create("Friday").unwrap();
    journey
        .place(song(&library, "c"), Place::new(0, 0))
        .unwrap();
    journey
        .place(song(&library, "a"), Place::new(1, 0))
        .unwrap();
    journey
        .place(song(&library, "d"), Place::new(2, 0))
        .unwrap();
    let change = library.send_journey(&journey).unwrap();

    library.approve_changes().run(&[change]).unwrap();

    assert_eq!(members(&root, "Friday"), ["c.mp3", "a.mp3", "d.mp3"]);
}

#[test]
fn a_journey_song_gone_from_the_home_is_left_out_and_named() {
    let (root, library) = library_at_home("send-missing");
    let mut journey = library.journeys().create("Friday").unwrap();
    journey
        .place(song(&library, "a"), Place::new(0, 0))
        .unwrap();
    journey
        .place(song(&library, "b"), Place::new(0, 1))
        .unwrap();
    let change = library.send_journey(&journey).unwrap();
    std::fs::remove_file(root.join("Music/b.mp3")).unwrap();

    let report = library.approve_changes().run(&[change]).unwrap();

    assert_eq!(members(&root, "Friday"), ["a.mp3"]);
    assert!(report.written[0].left_out[0].contains('b'));
}

//! A Traktor home, read and written on a copy of a fixture collection.

#![cfg(all(feature = "playlist-files", feature = "traktor"))]

mod support;

use curria::catalog::home::traktor::TraktorHome;
use curria::catalog::home::traktor::location::TraktorLocation;
use curria::catalog::home::{
    HomeLibrary, HomeLocation, HomePlaylistId, HomeSnapshot, HomeTrackId, PlaylistKind,
    PlaylistNode, SkipReason,
};
use std::path::{Path, PathBuf};
use support::home::home_root;
use support::test_library;

/// The fixture's music directory, as Traktor writes it.
const FIXTURE_DIR: &str = "/:Users/:dj/:Music/:";

/// A private copy of the fixture collection whose music directory is a
/// temporary one holding every track but `missing.mp3`.
fn fixture_collection(name: &str) -> (PathBuf, PathBuf) {
    let root = home_root(&format!("traktor-{name}"));
    let music = root.join("Music");
    std::fs::create_dir_all(music.join("Ambient")).unwrap();
    for file in ["a.mp3", "b.mp3", "Ambient/c.flac"] {
        std::fs::write(music.join(file), "").unwrap();
    }
    let music_dir =
        TraktorLocation::from_path(&music.join("x").to_string_lossy(), "Macintosh HD").dir;
    let nml = std::fs::read_to_string("tests/fixtures/traktor/collection.nml")
        .unwrap()
        .replace(FIXTURE_DIR, &music_dir);
    let collection = root.join("collection.nml");
    std::fs::write(&collection, nml).unwrap();
    (collection, root.join("backups"))
}

fn key_of(collection: &Path, file: &str) -> HomeTrackId {
    let music = collection.parent().unwrap().join("Music").join(file);
    HomeTrackId(TraktorLocation::from_path(&music.to_string_lossy(), "Macintosh HD").key())
}

fn playlist<'a>(snapshot: &'a HomeSnapshot, name: &str) -> &'a PlaylistNode {
    snapshot.playlists.iter().find(|p| p.name == name).unwrap()
}

/// Everything but the `PLAYLISTS` section.
fn outside_playlists(collection: &Path) -> (String, String) {
    let text = std::fs::read_to_string(collection).unwrap();
    let start = text.find("<PLAYLISTS>").unwrap();
    let end = text.find("</PLAYLISTS>").unwrap() + "</PLAYLISTS>".len();
    (text[..start].to_string(), text[end..].to_string())
}

#[test]
fn traktor_reads_local_tracks_by_location_key() {
    let (collection, backups) = fixture_collection("tracks");

    let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

    let mut ids: Vec<HomeTrackId> = snapshot.tracks.iter().map(|t| t.id.clone()).collect();
    ids.sort();
    assert_eq!(
        ids,
        vec![
            key_of(&collection, "Ambient/c.flac"),
            key_of(&collection, "a.mp3"),
            key_of(&collection, "b.mp3"),
        ]
    );
}

#[test]
fn traktor_streaming_and_missing_tracks_are_skipped() {
    let (collection, backups) = fixture_collection("skipped");

    let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

    let reasons: Vec<&SkipReason> = snapshot.skipped.iter().map(|s| &s.reason).collect();
    assert_eq!(
        reasons,
        vec![&SkipReason::FileNotFound, &SkipReason::CloudOnly]
    );
}

#[test]
fn traktor_reads_metadata_from_the_collection() {
    let (collection, backups) = fixture_collection("metadata");

    let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

    let a = &snapshot.tracks[0].metadata;
    assert_eq!(
        (
            a.title.as_deref(),
            a.genre.as_deref(),
            a.bpm,
            a.rating,
            a.year
        ),
        (
            Some("Waves & Shores"),
            Some("Downtempo"),
            Some(96.0),
            Some(4),
            Some(2019)
        )
    );
}

#[test]
fn traktor_reads_the_folder_playlist_and_smart_tree() {
    let (collection, backups) = fixture_collection("tree");

    let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

    let sets = playlist(&snapshot, "Sets");
    let peak = playlist(&snapshot, "Peak");
    let fast = playlist(&snapshot, "Fast");
    assert_eq!(
        (sets.kind, sets.id.0.as_str()),
        (PlaylistKind::Folder, "$ROOT/Sets")
    );
    assert_eq!(
        (peak.kind, peak.parent.as_ref(), peak.members.clone()),
        (
            PlaylistKind::Playlist,
            Some(&sets.id),
            vec![key_of(&collection, "b.mp3")]
        )
    );
    assert_eq!(
        (fast.kind, fast.parent.as_ref()),
        (PlaylistKind::Smart, None)
    );
}

#[test]
fn traktor_playlist_members_leave_out_missing_tracks() {
    let (collection, backups) = fixture_collection("members");

    let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

    assert_eq!(
        playlist(&snapshot, "Warmup").members,
        vec![
            key_of(&collection, "a.mp3"),
            key_of(&collection, "Ambient/c.flac")
        ]
    );
}

#[test]
fn adding_to_a_traktor_playlist_appends_and_keeps_the_rest_of_the_file() {
    let (collection, backups) = fixture_collection("append");
    let mut home = TraktorHome::new(&collection, &backups);
    let before = outside_playlists(&collection);
    let peak = playlist(&home.read().unwrap(), "Peak").id.clone();

    home.add_to_playlist(&peak, &key_of(&collection, "a.mp3"))
        .unwrap();

    assert_eq!(
        playlist(&home.read().unwrap(), "Peak").members,
        vec![key_of(&collection, "b.mp3"), key_of(&collection, "a.mp3")]
    );
    assert_eq!(outside_playlists(&collection), before);
}

#[test]
fn setting_a_traktor_genre_changes_nothing_else_in_the_collection() {
    let (collection, backups) = fixture_collection("genre");
    let before = std::fs::read_to_string(&collection).unwrap();
    let mut home = TraktorHome::new(&collection, &backups);

    home.set_genre(&key_of(&collection, "a.mp3"), "Downtempo; FLOWING")
        .unwrap();

    let after = std::fs::read_to_string(&collection).unwrap();
    let expected = before.replacen("GENRE=\"Downtempo\"", "GENRE=\"Downtempo; FLOWING\"", 1);
    assert_eq!(after, expected);
}

#[test]
fn a_traktor_genre_difference_waits_and_is_written_once_approved() {
    use curria::catalog::home::file_genre::write_file_genre;
    let (collection, backups) = fixture_collection("genre-approval");
    let file = collection.parent().unwrap().join("Music/a.mp3");
    std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
    write_file_genre(&file, "Downtempo; FLOWING").unwrap();
    let library = test_library();
    let location = HomeLocation::Traktor {
        collection_nml: collection.clone(),
        backup_dir: backups.clone(),
    };
    library.choose_home().run(&location).unwrap();
    library.sync().run().unwrap();
    let waiting = library.waiting_changes().list().unwrap();
    let unchanged = std::fs::read_to_string(&collection).unwrap();

    library.approve_changes().run(&[waiting[0].id]).unwrap();

    assert_eq!(waiting.len(), 1);
    assert!(unchanged.contains("GENRE=\"Downtempo\""));
    let genre = TraktorHome::new(&collection, &backups)
        .read()
        .unwrap()
        .tracks[0]
        .metadata
        .home_genre
        .clone();
    assert_eq!(genre.as_deref(), Some("Downtempo; FLOWING"));
}

#[test]
fn adding_to_a_traktor_playlist_recounts_its_entries() {
    let (collection, backups) = fixture_collection("entries");
    let mut home = TraktorHome::new(&collection, &backups);
    let peak = playlist(&home.read().unwrap(), "Peak").id.clone();

    home.add_to_playlist(&peak, &key_of(&collection, "a.mp3"))
        .unwrap();

    let text = std::fs::read_to_string(&collection).unwrap();
    assert!(text.contains(&format!("ENTRIES=\"2\" TYPE=\"LIST\" UUID=\"{}\"", peak.0)));
}

#[test]
fn a_track_not_in_the_traktor_collection_is_refused() {
    let (collection, backups) = fixture_collection("unknown");
    let mut home = TraktorHome::new(&collection, &backups);
    let before = std::fs::read(&collection).unwrap();
    let peak = playlist(&home.read().unwrap(), "Peak").id.clone();

    let added = home.add_to_playlist(&peak, &key_of(&collection, "missing.mp3"));

    assert!(added.is_err());
    assert_eq!(std::fs::read(&collection).unwrap(), before);
}

#[test]
fn creating_a_traktor_playlist_in_a_folder_shows_it_empty_there() {
    let (collection, backups) = fixture_collection("create");
    let mut home = TraktorHome::new(&collection, &backups);
    let before = outside_playlists(&collection);
    let sets = HomePlaylistId("$ROOT/Sets".into());

    let friday = home.create_playlist(Some(&sets), "Friday").unwrap();

    let node = playlist(&home.read().unwrap(), "Friday").clone();
    assert_eq!(
        (node.id, node.kind, node.parent, node.members),
        (friday, PlaylistKind::Playlist, Some(sets), vec![])
    );
    assert_eq!(outside_playlists(&collection), before);
}

#[test]
fn creating_a_traktor_folder_then_a_playlist_of_tracks_in_it() {
    let (collection, backups) = fixture_collection("folder");
    let mut home = TraktorHome::new(&collection, &backups);
    let tracks = [key_of(&collection, "b.mp3"), key_of(&collection, "a.mp3")];

    let curria = home.create_folder(None, "Curria").unwrap();
    home.create_playlist_of(Some(&curria), "flow", &tracks)
        .unwrap();

    let flow = playlist(&home.read().unwrap(), "flow").clone();
    assert_eq!((flow.parent, flow.members), (Some(curria), tracks.to_vec()));
}

#[test]
fn a_failed_traktor_write_leaves_the_collection_as_it_was() {
    let (collection, backups) = fixture_collection("interrupted");
    let mut home = TraktorHome::new(&collection, &backups);
    let before = std::fs::read(&collection).unwrap();
    std::fs::create_dir(collection.with_file_name("collection.nml.curria-tmp")).unwrap();

    let created = home.create_playlist(None, "Friday");

    assert!(created.is_err());
    assert_eq!(std::fs::read(&collection).unwrap(), before);
}

#[test]
fn traktor_backups_keep_the_ten_most_recent() {
    let (collection, backups) = fixture_collection("backups");
    let home = TraktorHome::new(&collection, &backups);

    for _ in 0..12 {
        home.back_up().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 10);
}

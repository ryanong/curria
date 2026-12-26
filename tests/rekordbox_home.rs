//! A Rekordbox home, read and written on a copy of a fixture library.

#![cfg(all(feature = "playlist-files", feature = "rekordbox"))]

mod support;

use curria::catalog::home::rekordbox::RekordboxHome;
use curria::catalog::home::{
    HomeLibrary, HomeLocation, HomeSnapshot, HomeTrackId, PlaylistKind, PlaylistNode, SkipReason,
};
use curria::catalog::write_to_home::PlaylistWrite;
use curria::{HomeChange, Library};
use rbox::masterdb::MasterDb;
use std::path::{Path, PathBuf};
use support::home::home_root;
use support::{fit, test_library};

/// A private copy of a fixture library, with every collection track
/// relocated to an empty file so it counts as local.
fn fixture_library(version: &str, name: &str) -> (PathBuf, PathBuf) {
    let root = home_root(&format!("rekordbox-{version}-{name}"));
    let library_dir = root.join("rekordbox");
    std::fs::create_dir_all(&library_dir).unwrap();
    for file in ["master.db", "masterPlaylists6.xml"] {
        std::fs::copy(
            format!("tests/fixtures/rekordbox/{version}/{file}"),
            library_dir.join(file),
        )
        .unwrap();
    }
    relocate_collection(&library_dir.join("master.db"), &root.join("Music"));
    (library_dir.join("master.db"), root.join("backups"))
}

fn relocate_collection(master_db: &Path, music_dir: &Path) {
    let db = MasterDb::new(master_db).unwrap();
    for mut content in db.get_contents().unwrap() {
        let original = content.folder_path.clone().unwrap_or_default();
        if original.contains("Sampler") {
            continue;
        }
        let file = music_dir.join(format!("{}.mp3", content.id));
        std::fs::write(&file, "").unwrap();
        content.folder_path = Some(file.to_string_lossy().into_owned());
        db.update_content(&content).unwrap();
    }
}

fn playlist<'a>(snapshot: &'a HomeSnapshot, name: &str) -> &'a PlaylistNode {
    snapshot.playlists.iter().find(|p| p.name == name).unwrap()
}

#[test]
fn rekordbox_reads_folders_and_their_playlists() {
    let (master_db, backups) = fixture_library("v6", "tree");

    let snapshot = RekordboxHome::open(&master_db, &backups)
        .unwrap()
        .read()
        .unwrap();

    let folder = playlist(&snapshot, "Folder");
    let sub = playlist(&snapshot, "Sub Playlist");
    assert_eq!(folder.kind, PlaylistKind::Folder);
    assert_eq!(
        (sub.kind, sub.parent.as_ref(), sub.members.len()),
        (PlaylistKind::Playlist, Some(&folder.id), 2)
    );
}

#[test]
fn rekordbox_leaves_sampler_presets_out_of_the_collection() {
    let (master_db, backups) = fixture_library("v7", "sampler");

    let snapshot = RekordboxHome::open(&master_db, &backups)
        .unwrap()
        .read()
        .unwrap();

    assert!(
        snapshot
            .tracks
            .iter()
            .all(|t| !t.metadata.path.contains("Sampler"))
    );
    assert!(!snapshot.tracks.is_empty());
}

#[test]
fn rekordbox_tracks_without_a_local_file_are_skipped() {
    let root = home_root("rekordbox-missing");
    std::fs::copy(
        "tests/fixtures/rekordbox/v6/master.db",
        root.join("master.db"),
    )
    .unwrap();

    let snapshot = RekordboxHome::open(&root.join("master.db"), &root.join("backups"))
        .unwrap()
        .read()
        .unwrap();

    assert!(snapshot.tracks.is_empty());
    assert!(
        snapshot
            .skipped
            .iter()
            .all(|s| s.reason == SkipReason::FileNotFound)
    );
}

#[test]
fn rekordbox_genre_comes_from_the_file_when_the_database_is_older() {
    use lofty::config::WriteOptions;
    use lofty::file::AudioFile;
    use lofty::file::TaggedFileExt;
    use lofty::tag::Accessor;
    let (master_db, backups) = fixture_library("v6", "stale-genre");
    let file = master_db
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("Music/253529738.mp3");
    std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
    let mut tagged = lofty::read_from_path(&file).unwrap();
    tagged
        .primary_tag_mut()
        .unwrap()
        .set_genre("House; FLOWING".into());
    tagged.save_to_path(&file, WriteOptions::default()).unwrap();
    MasterDb::new(&master_db)
        .unwrap()
        .update_content_genre("253529738", "House")
        .unwrap();

    let snapshot = RekordboxHome::open(&master_db, &backups)
        .unwrap()
        .read()
        .unwrap();

    let track = snapshot
        .tracks
        .iter()
        .find(|t| t.id.0 == "253529738")
        .unwrap();
    assert_eq!(track.metadata.genre.as_deref(), Some("House; FLOWING"));
}

#[test]
fn rekordbox_tracks_are_identified_by_content_id() {
    let (master_db, backups) = fixture_library("v6", "content-id");

    let snapshot = RekordboxHome::open(&master_db, &backups)
        .unwrap()
        .read()
        .unwrap();

    let track = snapshot
        .tracks
        .iter()
        .find(|t| t.id.0 == "253529738")
        .unwrap();
    assert!(track.metadata.path.ends_with("253529738.mp3"));
}

#[test]
fn adding_to_a_rekordbox_playlist_appends_at_the_end() {
    let (master_db, backups) = fixture_library("v7", "append");
    let mut home = RekordboxHome::open(&master_db, &backups).unwrap();
    let cues = playlist(&home.read().unwrap(), "CUE Analysis Playlist")
        .id
        .clone();
    let (first, second) = (
        HomeTrackId("73030455".into()),
        HomeTrackId("229237539".into()),
    );

    home.add_to_playlist(&cues, &first).unwrap();
    home.add_to_playlist(&cues, &second).unwrap();

    let members = playlist(&home.read().unwrap(), "CUE Analysis Playlist")
        .members
        .clone();
    assert_eq!(members, vec![first, second]);
}

#[test]
fn rekordbox_v6_sampler_presets_are_left_out_too() {
    let (master_db, backups) = fixture_library("v6", "sampler");

    let snapshot = RekordboxHome::open(&master_db, &backups)
        .unwrap()
        .read()
        .unwrap();

    assert_eq!(snapshot.tracks.len(), 2);
    assert!(snapshot.skipped.is_empty());
}

#[test]
fn creating_a_rekordbox_playlist_in_a_folder_shows_in_the_tree() {
    let (master_db, backups) = fixture_library("v7", "create");
    let mut home = RekordboxHome::open(&master_db, &backups).unwrap();
    let curria = home.create_folder(None, "Curria").unwrap();

    home.create_playlist(Some(&curria), "flow").unwrap();

    let flow = playlist(&home.read().unwrap(), "flow").clone();
    assert_eq!(
        (flow.kind, flow.parent),
        (PlaylistKind::Playlist, Some(curria))
    );
}

#[test]
fn rekordbox_backups_keep_the_ten_most_recent() {
    let (master_db, backups) = fixture_library("v7", "backups");
    let home = RekordboxHome::open(&master_db, &backups).unwrap();

    for _ in 0..12 {
        home.back_up().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }

    assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 10);
}

#[test]
fn a_track_written_to_a_rekordbox_training_playlist_is_seeded_on_sync() {
    let (master_db, backups) = fixture_library("v7", "round-trip");
    let library = rekordbox_library(&master_db, &backups);
    let cues = library
        .list_home_playlists()
        .find("CUE Analysis Playlist")
        .unwrap()
        .id;
    library
        .mark_training_playlist()
        .run(&cues, Some("flow"), None)
        .unwrap();

    let report = library
        .write_to_home()
        .run(&[PlaylistWrite::AddTrack {
            playlist: cues,
            track: HomeTrackId("73030455".into()),
        }])
        .unwrap();
    library.sync().run().unwrap();

    assert!(report.backup.is_some_and(|b| b.exists()));
    let track = library
        .catalog()
        .track_id_for_home_id("73030455")
        .unwrap()
        .unwrap();
    assert_eq!(
        library.catalog().labels_for(track).unwrap()[0].fit,
        Some(fit(4))
    );
}

fn rekordbox_library(master_db: &Path, backups: &Path) -> Library {
    let library = test_library();
    let location = HomeLocation::Rekordbox {
        master_db: master_db.into(),
        backup_dir: backups.into(),
    };
    library.choose_home().run(&location).unwrap();
    library.sync().run().unwrap();
    library
}

/// Give the first `count` tracks a real file whose genre is `genre`.
fn give_files_the_genre(master_db: &Path, count: usize, genre: &str) -> Vec<String> {
    use curria::catalog::home::file_genre::write_file_genre;
    let db = MasterDb::new(master_db).unwrap();
    let mut contents = db.get_contents().unwrap();
    contents.retain(|content| {
        let path = content.folder_path.clone().unwrap_or_default();
        content.rb_local_deleted == 0 && path.ends_with(&format!("{}.mp3", content.id))
    });
    contents
        .iter()
        .take(count)
        .map(|content| {
            let file = PathBuf::from(content.folder_path.clone().unwrap());
            std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
            write_file_genre(&file, genre).unwrap();
            content.id.clone()
        })
        .collect()
}

/// A third song, at a path ending in its content ID like the others.
fn add_a_song(master_db: &Path) {
    let db = MasterDb::new(master_db).unwrap();
    let music = master_db.parent().unwrap().parent().unwrap().join("Music");
    let draft = music.join("draft.mp3");
    std::fs::copy("tests/fixtures/audio/tone.mp3", &draft).unwrap();
    let mut content = db.create_content(&draft).unwrap();
    let file = music.join(format!("{}.mp3", content.id));
    std::fs::rename(&draft, &file).unwrap();
    content.folder_path = Some(file.to_string_lossy().into_owned());
    db.update_content(&content).unwrap();
}

fn home_genre(master_db: &Path, id: &str) -> Option<String> {
    let db = MasterDb::new(master_db).unwrap();
    let content = db.get_content_by_id(id).unwrap().unwrap();
    let genre_id = content.genre_id?;
    Some(db.get_genre_by_id(&genre_id).unwrap()?.name)
}

#[test]
fn genre_differences_wait_and_the_home_is_unchanged() {
    let (master_db, backups) = fixture_library("v6", "genre-waits");
    add_a_song(&master_db);
    let library = rekordbox_library(&master_db, &backups);
    let songs = give_files_the_genre(&master_db, 3, "Tribal");
    let before: Vec<_> = songs.iter().map(|id| home_genre(&master_db, id)).collect();

    let report = library.sync().run().unwrap();

    let after: Vec<_> = songs.iter().map(|id| home_genre(&master_db, id)).collect();
    assert_eq!(after, before);
    assert_eq!(report.genre_changes_waiting, 3);
    let waiting = library.waiting_changes().list().unwrap();
    let genres: Vec<_> = waiting
        .iter()
        .map(|change| match &change.change {
            HomeChange::SetGenre { genre, .. } => genre.as_str(),
            other => panic!("unexpected change {other:?}"),
        })
        .collect();
    assert_eq!(genres, ["Tribal", "Tribal", "Tribal"]);
}

#[test]
fn a_second_sync_does_not_queue_the_same_genre_again() {
    let (master_db, backups) = fixture_library("v6", "genre-once");
    let library = rekordbox_library(&master_db, &backups);
    give_files_the_genre(&master_db, 2, "Tribal");
    library.sync().run().unwrap();

    library.sync().run().unwrap();

    assert_eq!(library.waiting_changes().list().unwrap().len(), 2);
}

#[test]
fn an_approved_genre_change_is_written_to_rekordbox() {
    let (master_db, backups) = fixture_library("v6", "genre-write");
    let library = rekordbox_library(&master_db, &backups);
    let songs = give_files_the_genre(&master_db, 1, "Tribal");
    library.sync().run().unwrap();
    let waiting = library.waiting_changes().list().unwrap();

    let report = library.approve_changes().run(&[waiting[0].id]).unwrap();

    assert_eq!(home_genre(&master_db, &songs[0]).as_deref(), Some("Tribal"));
    assert!(report.backup.is_some_and(|backup| backup.exists()));
    assert_eq!(library.waiting_changes().list().unwrap(), []);
}

#[test]
fn a_skipped_playlist_is_dropped_and_the_genre_changes_are_written() {
    let (master_db, backups) = fixture_library("v6", "skip-one");
    add_a_song(&master_db);
    let library = rekordbox_library(&master_db, &backups);
    let songs = give_files_the_genre(&master_db, 3, "Tribal");
    library.sync().run().unwrap();
    let waiting = library.waiting_changes();
    let playlist = waiting
        .queue(&HomeChange::CreatePlaylist {
            name: "Sunday Wave".into(),
            songs: vec![],
        })
        .unwrap();
    waiting.discard(playlist).unwrap();
    let rest: Vec<_> = waiting.list().unwrap().iter().map(|c| c.id).collect();

    library.approve_changes().run(&rest).unwrap();

    let genres: Vec<_> = songs.iter().map(|id| home_genre(&master_db, id)).collect();
    assert_eq!(genres, vec![Some("Tribal".to_string()); 3]);
    let snapshot = RekordboxHome::open(&master_db, &backups)
        .unwrap()
        .read()
        .unwrap();
    assert!(snapshot.playlists.iter().all(|p| p.name != "Sunday Wave"));
    assert_eq!(library.waiting_changes().list().unwrap(), []);
}

#[test]
fn a_file_relocated_in_rekordbox_keeps_its_catalog_track() {
    let (master_db, backups) = fixture_library("v6", "relocate");
    let library = rekordbox_library(&master_db, &backups);
    let id = library
        .catalog()
        .track_id_for_home_id("253529738")
        .unwrap()
        .unwrap();
    let moved = master_db.parent().unwrap().join("moved.mp3");
    std::fs::write(&moved, "").unwrap();
    let db = MasterDb::new(&master_db).unwrap();
    let mut content = db.get_content_by_id("253529738").unwrap().unwrap();
    content.folder_path = Some(moved.to_string_lossy().into_owned());
    db.update_content(&content).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(report.added, 0);
    assert!(
        library
            .catalog()
            .track(id)
            .unwrap()
            .unwrap()
            .source
            .path
            .ends_with("moved.mp3")
    );
}

#[test]
fn renaming_a_training_playlist_in_rekordbox_keeps_its_label() {
    let (master_db, backups) = fixture_library("v6", "rename");
    let library = rekordbox_library(&master_db, &backups);
    let snapshot = RekordboxHome::open(&master_db, &backups)
        .unwrap()
        .read()
        .unwrap();
    let sub = playlist(&snapshot, "Sub Playlist").id.clone();
    library
        .mark_training_playlist()
        .run(&sub, Some("flow"), None)
        .unwrap();
    library.sync().run().unwrap();
    MasterDb::new(&master_db)
        .unwrap()
        .rename_playlist(&sub.0, "Flow ✓".into())
        .unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(
        (
            report.training[0].label.as_str(),
            report.training[0].changed()
        ),
        ("flow", false)
    );
}

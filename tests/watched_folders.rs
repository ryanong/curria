//! Watched folders: audio files read alongside the home library.

use curria::Library;
use curria::catalog::Fit;
use curria::catalog::watched_folders::FolderOutcome;
use std::path::{Path, PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("curria-watch-{name}-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn audio_file(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, b"").unwrap();
}

fn songs_in(library: &Library, folder: &str) -> usize {
    library
        .watched_folders()
        .list()
        .unwrap()
        .into_iter()
        .find(|f| f.path == folder)
        .unwrap()
        .songs
}

#[test]
fn a_new_folders_audio_files_become_songs() {
    let library = Library::in_memory().unwrap();
    let dir = temp_dir("read");
    audio_file(&dir.join("a.mp3"));
    audio_file(&dir.join("sub/b.flac"));
    std::fs::write(dir.join("notes.txt"), "not audio").unwrap();
    let folder = library.watched_folders().add(&dir).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(report.added, 2);
    assert_eq!(songs_in(&library, &folder), 2);
}

#[test]
fn syncing_with_no_home_and_no_folder_asks_for_one() {
    let library = Library::in_memory().unwrap();

    let error = library.sync().run().unwrap_err();

    assert!(error.to_string().contains("home library or folder"));
}

#[test]
fn a_file_gone_from_a_folder_is_marked_absent() {
    let library = Library::in_memory().unwrap();
    let dir = temp_dir("gone");
    audio_file(&dir.join("a.mp3"));
    audio_file(&dir.join("b.mp3"));
    let folder = library.watched_folders().add(&dir).unwrap();
    library.sync().run().unwrap();
    std::fs::remove_file(dir.join("b.mp3")).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(report.marked_absent, 1);
    assert_eq!(songs_in(&library, &folder), 1);
}

#[test]
fn an_unreadable_folder_keeps_its_songs_and_is_reported() {
    let library = Library::in_memory().unwrap();
    let dir = temp_dir("unplugged");
    audio_file(&dir.join("a.mp3"));
    let folder = library.watched_folders().add(&dir).unwrap();
    library.sync().run().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(report.marked_absent, 0);
    assert_eq!(report.folders[0].outcome, FolderOutcome::NotFound);
    assert_eq!(songs_in(&library, &folder), 1);
}

#[test]
fn a_removed_folders_songs_are_absent_but_keep_their_tags() {
    let library = Library::in_memory().unwrap();
    let dir = temp_dir("removed");
    audio_file(&dir.join("a.mp3"));
    let folder = library.watched_folders().add(&dir).unwrap();
    library.sync().run().unwrap();
    let song = library
        .catalog()
        .track_id_for_home_id(&format!("folder:{folder}/a.mp3"))
        .unwrap()
        .unwrap();
    library
        .catalog()
        .assign(song, "flow", Fit::new(4).unwrap())
        .unwrap();
    library.watched_folders().remove(&folder).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(report.marked_absent, 1);
    assert_eq!(library.catalog().labels_for(song).unwrap().len(), 1);
}

#[cfg(feature = "playlist-files")]
#[test]
fn a_file_the_home_holds_is_one_song() {
    use curria::catalog::home::location::HomeLocation;
    let library = Library::in_memory().unwrap();
    let root = temp_dir("overlap");
    audio_file(&root.join("Music/a.mp3"));
    std::fs::create_dir_all(root.join("Playlists")).unwrap();
    library
        .choose_home()
        .run(&HomeLocation::PlaylistFiles {
            music_dir: root.join("Music"),
            playlist_dir: root.join("Playlists"),
        })
        .unwrap();
    library.watched_folders().add(&root.join("Music")).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(report.added, 1);
}

//! Homes that are folders of playlist files, and libraries on them.

use super::test_library;
use curria::Library;
use curria::catalog::home::playlist_files::PlaylistFileHome;
use curria::catalog::home::{HomeLibrary, HomeLocation, HomePlaylistId};
use curria::catalog::mark_training_playlist::MarkOutcome;
use curria::catalog::{Fit, TrackId};
use std::path::{Path, PathBuf};

/// A fresh home root holding `Music/` and `Playlists/`.
pub fn home_root(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("curria-home-{name}-{unique}"));
    std::fs::create_dir_all(root.join("Music")).unwrap();
    std::fs::create_dir_all(root.join("Playlists")).unwrap();
    root
}

pub fn write_file(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

pub fn playlist_home(root: &Path) -> PlaylistFileHome {
    PlaylistFileHome::new(root.join("Music"), root.join("Playlists"))
}

pub fn members_of(home: &PlaylistFileHome, playlist: &str) -> Vec<String> {
    let snapshot = home.read().unwrap();
    let node = snapshot
        .playlists
        .iter()
        .find(|p| p.id.0 == playlist)
        .unwrap();
    node.members.iter().map(|m| m.0.clone()).collect()
}

pub fn playlist_location(root: &Path) -> HomeLocation {
    HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    }
}

/// A library whose home is a playlist-file home at `root`.
pub fn library_at_home(root: &Path) -> Library {
    let library = test_library();
    library.choose_home().run(&playlist_location(root)).unwrap();
    library
}

pub fn catalog_id(library: &Library, home_id: &str) -> TrackId {
    library
        .catalog()
        .track_id_for_home_id(home_id)
        .unwrap()
        .unwrap()
}

pub fn fit_of(library: &Library, home_id: &str, label: &str) -> Option<u8> {
    let id = catalog_id(library, home_id);
    let labels = library.catalog().labels_for(id).unwrap();
    labels
        .into_iter()
        .find(|l| l.name == label)
        .and_then(|l| l.fit.map(Fit::value))
}

pub fn mark(library: &Library, playlist: &str) -> MarkOutcome {
    library
        .mark_training_playlist()
        .run(&HomePlaylistId(playlist.into()), None, None)
        .unwrap()
}

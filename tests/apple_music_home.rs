//! Writes to the real Music library on this Mac. Ignored by default: run
//! with `cargo test --test apple_music_home -- --ignored` with Music
//! holding at least one downloaded song. Everything made is deleted after.

#![cfg(all(target_os = "macos", feature = "apple-music"))]

use curria::HomeLocation;
use curria::catalog::home::{HomePlaylistId, PlaylistKind};

fn delete_playlist(id: &HomePlaylistId) {
    let script = r#"function run(argv) {
      const music = Application("Music");
      music.delete(music.playlists.whose({persistentID: argv[0]})[0]);
    }"#;
    std::process::Command::new("osascript")
        .args(["-l", "JavaScript", "-e", script, &id.0])
        .status()
        .unwrap();
}

#[test]
#[ignore = "writes to the Music library on this Mac"]
fn a_playlist_made_in_a_folder_gets_its_song_and_a_genre_is_set() {
    let location = HomeLocation::apple_music().unwrap();
    let mut home = location.open().unwrap();
    let song = home.read().unwrap().tracks.remove(0);
    let original_genre = song.metadata.home_genre.clone().unwrap_or_default();

    let folder = home.create_folder(None, "Curria Test Folder").unwrap();
    let playlist = home
        .create_playlist(Some(&folder), "Curria Test Playlist")
        .unwrap();
    home.add_to_playlist(&playlist, &song.id).unwrap();
    home.set_genre(&song.id, "Curria Test Genre").unwrap();
    let after = home.read().unwrap();
    home.set_genre(&song.id, &original_genre).unwrap();
    delete_playlist(&playlist);
    delete_playlist(&folder);

    let made = after.playlists.iter().find(|p| p.id == playlist).unwrap();
    assert_eq!(made.parent, Some(folder.clone()));
    assert_eq!(made.kind, PlaylistKind::Playlist);
    assert_eq!(made.members, [song.id.clone()]);
    let renamed = after.tracks.iter().find(|t| t.id == song.id).unwrap();
    assert_eq!(
        renamed.metadata.home_genre.as_deref(),
        Some("Curria Test Genre")
    );
}

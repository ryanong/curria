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

fn clear_bpm(id: &curria::HomeTrackId) {
    let script = r#"function run(argv) {
      const music = Application("Music");
      music.libraryPlaylists[0].tracks.whose({persistentID: argv[0]})[0].bpm = 0;
    }"#;
    let status = std::process::Command::new("osascript")
        .args(["-l", "JavaScript", "-e", script, &id.0])
        .status()
        .unwrap();
    assert!(status.success());
}

#[test]
#[ignore = "writes to the Music library on this Mac"]
fn a_song_without_a_bpm_gets_one_and_one_with_a_bpm_keeps_it() {
    let location = HomeLocation::apple_music().unwrap();
    let mut home = location.open().unwrap();
    let song = home
        .read()
        .unwrap()
        .tracks
        .into_iter()
        .find(|track| track.metadata.bpm.is_none())
        .expect("a song with no BPM in Music");

    home.set_bpm(&song.id, 84, None).unwrap();
    let after = home.read().unwrap();
    let second = home.set_bpm(&song.id, 90, None);
    clear_bpm(&song.id);

    let written = after.tracks.iter().find(|t| t.id == song.id).unwrap();
    assert_eq!(written.metadata.bpm, Some(84.0));
    assert!(second.unwrap_err().to_string().contains("84"));
}

#[test]
#[ignore = "writes to the Music library on this Mac"]
fn a_bpm_is_corrected_only_while_music_still_has_the_one_replaced() {
    let location = HomeLocation::apple_music().unwrap();
    let mut home = location.open().unwrap();
    let song = home
        .read()
        .unwrap()
        .tracks
        .into_iter()
        .find(|track| track.metadata.bpm.is_none())
        .expect("a song with no BPM in Music");

    let missing = home.set_bpm(&song.id, 63, Some(126));
    home.set_bpm(&song.id, 126, None).unwrap();
    let corrected = home.set_bpm(&song.id, 63, Some(126));
    let changed_since = home.set_bpm(&song.id, 70, Some(126));
    let after = home.read().unwrap();
    clear_bpm(&song.id);

    assert!(missing.unwrap_err().to_string().contains("no longer"));
    corrected.unwrap();
    assert!(changed_since.unwrap_err().to_string().contains("63"));
    let written = after.tracks.iter().find(|t| t.id == song.id).unwrap();
    assert_eq!(written.metadata.bpm, Some(63.0));
}

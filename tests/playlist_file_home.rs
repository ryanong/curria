//! A home that is a music folder and a folder of playlist files.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

mod support;

use curria::catalog::home::playlist_files::PlaylistFileHome;
use curria::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeTrackId, PlaylistKind, SkipReason, WriteReadiness,
};
use support::home::{home_root, members_of, playlist_home, write_file};

#[test]
fn playlist_files_identify_tracks_by_path_under_the_music_directory() {
    let root = home_root("track-ids");
    write_file(&root.join("Music/Artist/a.mp3"), "");
    write_file(&root.join("Music/notes.txt"), "");

    let snapshot = playlist_home(&root).read().unwrap();

    let ids: Vec<_> = snapshot.tracks.iter().map(|t| t.id.0.as_str()).collect();
    assert_eq!(ids, vec!["Artist/a.mp3"]);
}

#[test]
fn playlist_files_resolve_relative_entries_from_the_playlist_directory() {
    let root = home_root("relative");
    write_file(&root.join("Music/track.mp3"), "");
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/track.mp3\n");

    let members = members_of(&playlist_home(&root), "flow.m3u8");

    assert_eq!(members, vec!["track.mp3"]);
}

#[test]
fn playlist_files_accept_absolute_and_file_uri_entries() {
    let root = home_root("absolute");
    write_file(&root.join("Music/a b.mp3"), "");
    write_file(&root.join("Music/c.mp3"), "");
    let absolute = root.join("Music/c.mp3");
    let uri = format!("file://{}", root.join("Music/a%20b.mp3").display());
    write_file(
        &root.join("Playlists/mix.m3u8"),
        &format!("{}\n{uri}\n", absolute.display()),
    );

    let members = members_of(&playlist_home(&root), "mix.m3u8");

    assert_eq!(members, vec!["c.mp3", "a b.mp3"]);
}

#[test]
fn playlist_files_skip_entries_whose_file_is_missing() {
    let root = home_root("missing");
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/gone.mp3\n");

    let snapshot = playlist_home(&root).read().unwrap();

    assert_eq!(snapshot.skipped.len(), 1);
    assert_eq!(snapshot.skipped[0].reason, SkipReason::FileNotFound);
}

#[test]
fn playlist_files_skip_copy_protected_purchases_as_protected() {
    let root = home_root("protected");
    write_file(&root.join("Music/old.m4p"), "drm");
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/old.m4p\n");

    let snapshot = playlist_home(&root).read().unwrap();

    assert_eq!(snapshot.skipped[0].reason, SkipReason::Protected);
}

#[test]
fn playlist_files_read_subdirectories_as_folders() {
    let root = home_root("folders");
    write_file(&root.join("Playlists/Sets/Friday.m3u8"), "#EXTM3U\n");

    let snapshot = playlist_home(&root).read().unwrap();

    let folder = snapshot
        .playlists
        .iter()
        .find(|p| p.id.0 == "Sets")
        .unwrap();
    let friday = snapshot
        .playlists
        .iter()
        .find(|p| p.id.0 == "Sets/Friday.m3u8")
        .unwrap();
    assert_eq!(folder.kind, PlaylistKind::Folder);
    assert_eq!(
        (friday.name.as_str(), friday.parent.as_ref()),
        ("Friday", Some(&folder.id))
    );
}

#[test]
fn playlist_files_read_latin1_m3u() {
    let root = home_root("latin1");
    write_file(&root.join("Music/Beyoncé.mp3"), "");
    std::fs::write(root.join("Playlists/old.m3u"), b"../Music/Beyonc\xe9.mp3\n").unwrap();

    let members = members_of(&playlist_home(&root), "old.m3u");

    assert_eq!(members, vec!["Beyoncé.mp3"]);
}

#[test]
fn appending_to_a_playlist_file_keeps_every_existing_line() {
    let root = home_root("append");
    write_file(&root.join("Music/old.mp3"), "");
    write_file(&root.join("Music/new.mp3"), "");
    let existing = "#EXTM3U\n# warmup picks\n#EXTINF:300,Someone - Old\n../Music/old.mp3\n";
    write_file(&root.join("Playlists/flow.m3u8"), existing);
    let mut home = playlist_home(&root);

    home.add_to_playlist(
        &HomePlaylistId("flow.m3u8".into()),
        &HomeTrackId("new.mp3".into()),
    )
    .unwrap();

    let text = std::fs::read_to_string(root.join("Playlists/flow.m3u8")).unwrap();
    assert!(text.starts_with(existing));
    assert!(text.ends_with("#EXTINF:-1,new\n../Music/new.mp3\n"));
}

#[test]
fn appending_keeps_the_absolute_path_style_a_playlist_uses() {
    let root = home_root("append-absolute");
    write_file(&root.join("Music/old.mp3"), "");
    write_file(&root.join("Music/new.mp3"), "");
    let music = std::path::absolute(root.join("Music")).unwrap();
    write_file(
        &root.join("Playlists/flow.m3u8"),
        &format!("{}\n", music.join("old.mp3").display()),
    );
    let mut home = playlist_home(&root);

    home.add_to_playlist(
        &HomePlaylistId("flow.m3u8".into()),
        &HomeTrackId("new.mp3".into()),
    )
    .unwrap();

    let text = std::fs::read_to_string(root.join("Playlists/flow.m3u8")).unwrap();
    assert!(text.ends_with(&format!("{}\n", music.join("new.mp3").display())));
}

#[test]
fn appending_keeps_an_edit_made_after_the_last_read() {
    let root = home_root("append-after-edit");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(&root.join("Music/b.mp3"), "");
    write_file(&root.join("Playlists/flow.m3u8"), "");
    let mut home = playlist_home(&root);
    home.read().unwrap();
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/a.mp3\n");

    home.add_to_playlist(
        &HomePlaylistId("flow.m3u8".into()),
        &HomeTrackId("b.mp3".into()),
    )
    .unwrap();

    assert_eq!(members_of(&home, "flow.m3u8"), vec!["a.mp3", "b.mp3"]);
}

#[test]
fn creating_a_playlist_in_a_folder_writes_an_m3u8_file() {
    let root = home_root("create");
    let mut home = playlist_home(&root);
    let sets = home.create_folder(None, "Sets").unwrap();

    let friday = home.create_playlist(Some(&sets), "Friday").unwrap();

    assert_eq!(friday.0, "Sets/Friday.m3u8");
    assert_eq!(
        std::fs::read_to_string(root.join("Playlists/Sets/Friday.m3u8")).unwrap(),
        "#EXTM3U\n"
    );
}

#[test]
fn a_playlist_file_home_is_blocked_without_its_playlist_directory() {
    let root = home_root("blocked");
    let home = PlaylistFileHome::new(root.join("Music"), root.join("Nowhere"));

    let readiness = home.write_readiness();

    assert!(matches!(readiness, WriteReadiness::Blocked(_)));
}

#[test]
fn appending_to_a_latin1_m3u_is_refused_rather_than_reencoded() {
    let root = home_root("latin1-append");
    write_file(&root.join("Music/new.mp3"), "");
    std::fs::write(root.join("Playlists/old.m3u"), b"../Music/Beyonc\xe9.mp3\n").unwrap();
    let mut home = playlist_home(&root);

    let result = home.add_to_playlist(
        &HomePlaylistId("old.m3u".into()),
        &HomeTrackId("new.mp3".into()),
    );

    assert!(result.is_err());
    assert_eq!(
        std::fs::read(root.join("Playlists/old.m3u")).unwrap(),
        b"../Music/Beyonc\xe9.mp3\n"
    );
}

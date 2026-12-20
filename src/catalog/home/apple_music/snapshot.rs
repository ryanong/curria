//! A loaded Music library as a [`HomeSnapshot`].

use std::path::{Path, PathBuf};

use crate::catalog::home::apple_music::library_reader::{
    MusicItem, MusicLibrary, MusicPlaylist, MusicPlaylistKind,
};
use crate::catalog::home::file_tags::genre_preferring_file;
use crate::catalog::home::{
    HomePlaylistId, HomeSnapshot, HomeTrack, HomeTrackId, PlaylistKind, PlaylistNode, SkipReason,
    SkippedEntry, is_protected_file,
};
use crate::catalog::track_metadata::TrackMetadata;

/// Music's rating points per star; five stars is 100.
const RATING_PER_STAR: i32 = 20;

/// Songs only; other media kinds are left out without being reported.
/// Music's own playlists are hidden.
pub fn to_snapshot(library: &MusicLibrary) -> HomeSnapshot {
    let mut snapshot = HomeSnapshot::default();
    for item in library.items.iter().filter(|item| item.is_song) {
        match local_file(item) {
            Ok(path) => snapshot.tracks.push(HomeTrack {
                id: HomeTrackId(item.id.clone()),
                metadata: metadata(item, &path),
            }),
            Err(reason) => snapshot.skipped.push(SkippedEntry {
                entry: describe(item),
                reason,
            }),
        }
    }
    snapshot.playlists = library
        .playlists
        .iter()
        .filter(|playlist| !playlist.is_built_in)
        .map(playlist_node)
        .collect();
    snapshot
}

fn local_file(item: &MusicItem) -> Result<PathBuf, SkipReason> {
    let path = item.path.clone().ok_or(SkipReason::CloudOnly)?;
    if item.is_protected || is_protected_file(&path) {
        return Err(SkipReason::Protected);
    }
    match path.is_file() {
        true => Ok(path),
        false => Err(SkipReason::FileNotFound),
    }
}

fn describe(item: &MusicItem) -> String {
    match &item.artist {
        Some(artist) => format!("{} – {artist} (Music)", item.title),
        None => format!("{} (Music)", item.title),
    }
}

fn metadata(item: &MusicItem, path: &Path) -> TrackMetadata {
    let home_genre = Some(item.genre.clone()).filter(|genre| !genre.is_empty());
    TrackMetadata {
        path: path.to_string_lossy().into_owned(),
        title: Some(item.title.clone()).filter(|title| !title.is_empty()),
        artist: item.artist.clone(),
        album: item.album.clone(),
        genre: genre_preferring_file(path, home_genre),
        home_genre: Some(item.genre.clone()),
        year: item.year,
        track_number: item.track_number,
        rating: Some(item.rating / RATING_PER_STAR).filter(|stars| *stars > 0),
        duration_secs: Some(item.duration_ms as f64 / 1000.0).filter(|secs| *secs > 0.0),
        bpm: item.bpm,
        play_count: Some(item.play_count).filter(|count| *count > 0),
        ..Default::default()
    }
}

fn playlist_node(playlist: &MusicPlaylist) -> PlaylistNode {
    let kind = match playlist.kind {
        MusicPlaylistKind::Folder => PlaylistKind::Folder,
        MusicPlaylistKind::Regular => PlaylistKind::Playlist,
        MusicPlaylistKind::Smart | MusicPlaylistKind::Genius => PlaylistKind::Smart,
    };
    let members = match kind {
        PlaylistKind::Folder => Vec::new(),
        _ => playlist.members.iter().cloned().map(HomeTrackId).collect(),
    };
    PlaylistNode {
        id: HomePlaylistId(playlist.id.clone()),
        parent: playlist.parent.clone().map(HomePlaylistId),
        name: playlist.name.clone(),
        kind,
        members,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("curria-music-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, b"not really audio").unwrap();
        path
    }

    fn song(id: &str, path: Option<PathBuf>) -> MusicItem {
        MusicItem {
            id: id.into(),
            is_song: true,
            path,
            title: format!("Song {id}"),
            ..Default::default()
        }
    }

    fn playlist(id: &str, kind: MusicPlaylistKind, is_built_in: bool) -> MusicPlaylist {
        MusicPlaylist {
            id: id.into(),
            parent: None,
            name: format!("Playlist {id}"),
            kind,
            is_built_in,
            members: vec!["A".into()],
        }
    }

    fn reasons(snapshot: &HomeSnapshot) -> Vec<SkipReason> {
        snapshot.skipped.iter().map(|s| s.reason.clone()).collect()
    }

    #[test]
    fn a_downloaded_purchase_is_read_at_its_file() {
        let path = song_file("bought.m4a");
        let library = MusicLibrary {
            items: vec![song("A", Some(path.clone()))],
            ..Default::default()
        };

        let snapshot = to_snapshot(&library);

        assert_eq!(snapshot.tracks[0].id, HomeTrackId("A".into()));
        assert_eq!(snapshot.tracks[0].metadata.path, path.to_string_lossy());
    }

    #[test]
    fn only_songs_are_read() {
        let video = MusicItem {
            is_song: false,
            ..song("V", Some(song_file("clip.m4v")))
        };
        let library = MusicLibrary {
            items: vec![video],
            ..Default::default()
        };

        let snapshot = to_snapshot(&library);

        assert!(snapshot.tracks.is_empty() && snapshot.skipped.is_empty());
    }

    #[test]
    fn a_song_without_a_file_is_cloud_only() {
        let library = MusicLibrary {
            items: vec![song("A", None)],
            ..Default::default()
        };

        assert_eq!(reasons(&to_snapshot(&library)), [SkipReason::CloudOnly]);
    }

    #[test]
    fn a_drm_flagged_song_is_protected() {
        let item = MusicItem {
            is_protected: true,
            ..song("A", Some(song_file("old.m4a")))
        };
        let library = MusicLibrary {
            items: vec![item],
            ..Default::default()
        };

        assert_eq!(reasons(&to_snapshot(&library)), [SkipReason::Protected]);
    }

    #[test]
    fn an_m4p_file_is_protected() {
        let library = MusicLibrary {
            items: vec![song("A", Some(song_file("old.m4p")))],
            ..Default::default()
        };

        assert_eq!(reasons(&to_snapshot(&library)), [SkipReason::Protected]);
    }

    #[test]
    fn a_missing_file_is_not_found() {
        let library = MusicLibrary {
            items: vec![song("A", Some(PathBuf::from("/nowhere/gone.m4a")))],
            ..Default::default()
        };

        assert_eq!(reasons(&to_snapshot(&library)), [SkipReason::FileNotFound]);
    }

    #[test]
    fn music_own_playlists_are_hidden() {
        let library = MusicLibrary {
            playlists: vec![
                playlist("LIB", MusicPlaylistKind::Regular, true),
                playlist("MINE", MusicPlaylistKind::Regular, false),
            ],
            ..Default::default()
        };

        let snapshot = to_snapshot(&library);

        let ids: Vec<_> = snapshot.playlists.iter().map(|p| p.id.0.as_str()).collect();
        assert_eq!(ids, ["MINE"]);
    }

    #[test]
    fn smart_and_genius_playlists_are_never_write_targets() {
        let library = MusicLibrary {
            playlists: vec![
                playlist("S", MusicPlaylistKind::Smart, false),
                playlist("G", MusicPlaylistKind::Genius, false),
            ],
            ..Default::default()
        };

        let kinds: Vec<_> = to_snapshot(&library)
            .playlists
            .iter()
            .map(|p| p.kind)
            .collect();

        assert_eq!(kinds, [PlaylistKind::Smart, PlaylistKind::Smart]);
    }

    #[test]
    fn the_tree_keeps_folders_and_parents() {
        let folder = playlist("F", MusicPlaylistKind::Folder, false);
        let child = MusicPlaylist {
            parent: Some("F".into()),
            ..playlist("P", MusicPlaylistKind::Regular, false)
        };
        let library = MusicLibrary {
            playlists: vec![folder, child],
            ..Default::default()
        };

        let snapshot = to_snapshot(&library);

        assert_eq!(snapshot.playlists[0].kind, PlaylistKind::Folder);
        assert!(snapshot.playlists[0].members.is_empty());
        assert_eq!(
            snapshot.playlists[1].parent,
            Some(HomePlaylistId("F".into()))
        );
        assert_eq!(snapshot.playlists[1].members, [HomeTrackId("A".into())]);
    }
}

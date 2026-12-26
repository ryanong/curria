//! Writing a batch of changes to a home.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

use curria::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeSnapshot, HomeTrackId, PlaylistKind, PlaylistNode,
    WriteReadiness,
};
use curria::catalog::write_to_home::{PlaylistWrite, apply};
use std::path::PathBuf;

/// A home whose tree is given and whose writes are only recorded.
struct RecordingHome {
    readiness: WriteReadiness,
    playlists: Vec<PlaylistNode>,
    added: Vec<(String, String)>,
}

impl RecordingHome {
    fn with_playlist(id: &str, kind: PlaylistKind) -> Self {
        Self {
            readiness: WriteReadiness::Ready,
            playlists: vec![PlaylistNode {
                id: HomePlaylistId(id.into()),
                parent: None,
                name: id.into(),
                kind,
                members: Vec::new(),
            }],
            added: Vec::new(),
        }
    }
}

impl HomeLibrary for RecordingHome {
    fn read(&self) -> anyhow::Result<HomeSnapshot> {
        Ok(HomeSnapshot {
            playlists: self.playlists.clone(),
            ..Default::default()
        })
    }
    fn write_readiness(&self) -> WriteReadiness {
        self.readiness.clone()
    }
    fn back_up(&self) -> anyhow::Result<Option<PathBuf>> {
        Ok(Some(PathBuf::from("/backups/library.db")))
    }
    fn add_to_playlist(
        &mut self,
        playlist: &HomePlaylistId,
        track: &HomeTrackId,
    ) -> anyhow::Result<()> {
        self.added.push((playlist.0.clone(), track.0.clone()));
        Ok(())
    }
    fn create_playlist(
        &mut self,
        _: Option<&HomePlaylistId>,
        name: &str,
    ) -> anyhow::Result<HomePlaylistId> {
        Ok(HomePlaylistId(name.into()))
    }
    fn create_folder(
        &mut self,
        _: Option<&HomePlaylistId>,
        name: &str,
    ) -> anyhow::Result<HomePlaylistId> {
        Ok(HomePlaylistId(name.into()))
    }
}

fn add(playlist: &str, track: &str) -> PlaylistWrite {
    PlaylistWrite::AddTrack {
        playlist: HomePlaylistId(playlist.into()),
        track: HomeTrackId(track.into()),
    }
}

#[test]
fn a_write_batch_backs_up_the_home_before_writing() {
    let mut home = RecordingHome::with_playlist("flow", PlaylistKind::Playlist);

    let report = apply(&mut home, &[add("flow", "t1"), add("flow", "t2")]).unwrap();

    assert_eq!(report.backup, Some(PathBuf::from("/backups/library.db")));
    assert_eq!(
        home.added,
        vec![("flow".into(), "t1".into()), ("flow".into(), "t2".into())]
    );
}

#[test]
fn a_batch_adding_to_a_smart_playlist_writes_nothing() {
    let mut home = RecordingHome::with_playlist("rules", PlaylistKind::Smart);
    home.playlists.push(
        RecordingHome::with_playlist("flow", PlaylistKind::Playlist)
            .playlists
            .remove(0),
    );

    let result = apply(&mut home, &[add("flow", "t1"), add("rules", "t2")]);

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("smart playlists are rule-based")
    );
    assert!(home.added.is_empty());
}

#[test]
fn a_blocked_home_refuses_a_batch() {
    let mut home = RecordingHome::with_playlist("flow", PlaylistKind::Playlist);
    home.readiness = WriteReadiness::Blocked("Close Rekordbox".into());

    let result = apply(&mut home, &[add("flow", "t1")]);

    assert!(result.unwrap_err().to_string().contains("Close Rekordbox"));
    assert!(home.added.is_empty());
}

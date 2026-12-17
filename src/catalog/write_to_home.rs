//! Apply a batch of playlist writes to the home library: check it can be
//! written, back it up, then write. Every write is checked against the
//! home's current tree before anything changes.

use anyhow::{Result, anyhow, bail};
use std::path::PathBuf;

use crate::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeRepository, HomeSnapshot, HomeTrackId, PlaylistKind,
    ensure_writable,
};
use crate::infra::db::Db;

/// One narrow change to the home's playlists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistWrite {
    AddTrack {
        playlist: HomePlaylistId,
        track: HomeTrackId,
    },
    CreatePlaylist {
        parent: Option<HomePlaylistId>,
        name: String,
    },
    CreateFolder {
        parent: Option<HomePlaylistId>,
        name: String,
    },
}

/// What a batch did.
#[derive(Debug, Clone, Default)]
pub struct WriteReport {
    /// Where the home was copied before writing, when its kind needs one.
    pub backup: Option<PathBuf>,
    pub applied: usize,
    /// IDs the home gave created playlists and folders, in batch order.
    pub created: Vec<HomePlaylistId>,
}

pub struct WriteToHome<'a> {
    db: &'a Db,
}

impl<'a> WriteToHome<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self, writes: &[PlaylistWrite]) -> Result<WriteReport> {
        let location = HomeRepository::new(self.db.conn())
            .home()?
            .ok_or_else(|| anyhow!("No home library chosen. Choose one before writing to it."))?;
        let mut home = location.open()?;
        apply(home.as_mut(), writes)
    }
}

/// Apply `writes` to an already-open home.
pub fn apply(home: &mut dyn HomeLibrary, writes: &[PlaylistWrite]) -> Result<WriteReport> {
    ensure_writable(home)?;
    let snapshot = home.read()?;
    for write in writes {
        check_target(&snapshot, write)?;
    }
    let mut report = WriteReport {
        backup: home.back_up()?,
        ..Default::default()
    };
    for write in writes {
        match write {
            PlaylistWrite::AddTrack { playlist, track } => home.add_to_playlist(playlist, track)?,
            PlaylistWrite::CreatePlaylist { parent, name } => report
                .created
                .push(home.create_playlist(parent.as_ref(), name)?),
            PlaylistWrite::CreateFolder { parent, name } => report
                .created
                .push(home.create_folder(parent.as_ref(), name)?),
        }
        report.applied += 1;
    }
    Ok(report)
}

/// Refuse a write whose target cannot take it, before any write is made.
fn check_target(snapshot: &HomeSnapshot, write: &PlaylistWrite) -> Result<()> {
    match write {
        PlaylistWrite::AddTrack { playlist, .. } => match kind_of(snapshot, playlist)? {
            PlaylistKind::Playlist => Ok(()),
            PlaylistKind::Smart => {
                bail!(
                    "'{}': smart playlists are rule-based and cannot be added to",
                    playlist.0
                )
            }
            PlaylistKind::Folder => bail!("'{}' is a folder, not a playlist", playlist.0),
        },
        PlaylistWrite::CreatePlaylist {
            parent: Some(parent),
            ..
        }
        | PlaylistWrite::CreateFolder {
            parent: Some(parent),
            ..
        } => match kind_of(snapshot, parent)? {
            PlaylistKind::Folder => Ok(()),
            _ => bail!("'{}' is not a folder", parent.0),
        },
        _ => Ok(()),
    }
}

fn kind_of(snapshot: &HomeSnapshot, id: &HomePlaylistId) -> Result<PlaylistKind> {
    snapshot
        .playlists
        .iter()
        .find(|node| &node.id == id)
        .map(|node| node.kind)
        .ok_or_else(|| anyhow!("No playlist '{}' in the home library", id.0))
}

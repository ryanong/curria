//! The user marks a playlist in the home as a training playlist: its label
//! follows the playlist's membership from the next sync on.

use anyhow::{Result, anyhow, bail};

use crate::catalog::home::{
    HomeLocation, HomePlaylistId, HomeRepository, HomeTrackId, PlaylistKind, PlaylistNode,
};
use crate::catalog::waiting_changes::{HomeChange, WaitingChanges};
use crate::catalog::write_to_home::{PlaylistWrite, apply};
use crate::catalog::{CatalogRepository, LabelRepository, TrackId};
use crate::infra::db::Db;

/// What to do with a label's positive examples outside the playlist, when the
/// label already has examples from before it was linked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExistingExamples {
    /// Add those tracks to the playlist in the home, keeping their examples.
    AddToPlaylist,
    /// Keep their examples, and ask to add those tracks to the playlist once
    /// the user approves the change.
    AddWhenApproved,
    /// Withdraw their positive examples.
    Withdraw,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkOutcome {
    Linked {
        label: String,
    },
    /// The label holds positives outside the playlist; mark again with an
    /// [`ExistingExamples`] choice.
    NeedsDecision {
        label: String,
        outside: Vec<TrackId>,
    },
}

pub struct MarkTrainingPlaylist<'a> {
    db: &'a Db,
}

impl<'a> MarkTrainingPlaylist<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Link `playlist` to `label`, or to the playlist's name when `label` is
    /// `None`.
    pub fn run(
        &self,
        playlist: &HomePlaylistId,
        label: Option<&str>,
        existing: Option<ExistingExamples>,
    ) -> Result<MarkOutcome> {
        let location = self.home()?;
        let node = find_playlist(&location, playlist)?;
        let label = label
            .map(str::to_string)
            .unwrap_or_else(|| node.name.clone());
        self.refuse_collisions(&label, playlist)?;

        let outside = self.positives_outside(&label, &node.members)?;
        match (outside.is_empty(), existing) {
            (true, _) => {}
            (false, None) => return Ok(MarkOutcome::NeedsDecision { label, outside }),
            (false, Some(ExistingExamples::Withdraw)) => self.withdraw(&label, &outside)?,
            (false, Some(ExistingExamples::AddToPlaylist)) => {
                self.add_to_playlist(&location, playlist, &outside)?
            }
            (false, Some(ExistingExamples::AddWhenApproved)) => {
                return self.link_and_queue(label, &node, outside);
            }
        }
        HomeRepository::new(self.db.conn()).link(&label, playlist)?;
        Ok(MarkOutcome::Linked { label })
    }

    fn home(&self) -> Result<HomeLocation> {
        HomeRepository::new(self.db.conn()).home()?.ok_or_else(|| {
            anyhow!("No home library chosen. Choose one before marking training playlists.")
        })
    }

    fn refuse_collisions(&self, label: &str, playlist: &HomePlaylistId) -> Result<()> {
        for linked in HomeRepository::new(self.db.conn()).training_playlists()? {
            if linked.label == label {
                bail!(
                    "'{label}' is already linked to playlist '{}'. Choose another label name.",
                    linked.playlist.0
                );
            }
            if &linked.playlist == playlist {
                bail!(
                    "Playlist '{}' is already the training playlist for '{}'",
                    playlist.0,
                    linked.label
                );
            }
        }
        Ok(())
    }

    fn positives_outside(&self, label: &str, members: &[HomeTrackId]) -> Result<Vec<TrackId>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let labels = LabelRepository::new(self.db.conn());
        let mut outside = Vec::new();
        for track_id in labels.positive_tracks(label)? {
            let home_id = catalog.home_track_id(track_id)?.map(HomeTrackId);
            if !home_id.is_some_and(|id| members.contains(&id)) {
                outside.push(track_id);
            }
        }
        Ok(outside)
    }

    fn withdraw(&self, label: &str, tracks: &[TrackId]) -> Result<()> {
        let tx = self.db.transaction()?;
        for &track_id in tracks {
            LabelRepository::new(&tx).withdraw_positive(track_id, label)?;
        }
        Ok(tx.commit()?)
    }

    fn link_and_queue(
        &self,
        label: String,
        playlist: &PlaylistNode,
        outside: Vec<TrackId>,
    ) -> Result<MarkOutcome> {
        if playlist.kind == PlaylistKind::Smart {
            bail!(
                "'{}' follows rules, so songs cannot be added to it",
                playlist.name
            );
        }
        let tx = self.db.transaction()?;
        WaitingChanges::over(&tx).queue(&HomeChange::AddToPlaylist {
            playlist: playlist.id.clone(),
            name: playlist.name.clone(),
            songs: outside,
        })?;
        HomeRepository::new(&tx).link(&label, &playlist.id)?;
        tx.commit()?;
        Ok(MarkOutcome::Linked { label })
    }

    fn add_to_playlist(
        &self,
        location: &HomeLocation,
        playlist: &HomePlaylistId,
        tracks: &[TrackId],
    ) -> Result<()> {
        let catalog = CatalogRepository::new(self.db.conn());
        let mut writes = Vec::new();
        for &track_id in tracks {
            let home_id = catalog.home_track_id(track_id)?.ok_or_else(|| {
                anyhow!("Track {track_id} is not in the home library, so it cannot be added to the playlist")
            })?;
            writes.push(PlaylistWrite::AddTrack {
                playlist: playlist.clone(),
                track: HomeTrackId(home_id),
            });
        }
        apply(location.open()?.as_mut(), &writes)?;
        Ok(())
    }
}

fn find_playlist(location: &HomeLocation, playlist: &HomePlaylistId) -> Result<PlaylistNode> {
    let node = location
        .open()?
        .read()?
        .playlists
        .into_iter()
        .find(|node| &node.id == playlist)
        .ok_or_else(|| anyhow!("No playlist '{}' in the home library", playlist.0))?;
    if node.kind == PlaylistKind::Folder {
        bail!(
            "'{}' is a folder; only playlists can be training playlists",
            playlist.0
        );
    }
    Ok(node)
}

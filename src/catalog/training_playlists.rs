//! Keeping each training playlist's label in step with the playlist's
//! membership in the home: members hold positive examples, leavers lose them.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::{BTreeSet, HashMap};

use crate::catalog::home::{
    HomePlaylistId, HomeRepository, HomeSnapshot, HomeTrackId, TrainingPlaylist,
};
use crate::catalog::repository::Membership;
use crate::catalog::{CatalogRepository, TrackId};

/// How one training playlist's label changed in a sync.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrainingPlaylistChange {
    pub label: String,
    /// Tracks that joined the playlist since the last sync.
    pub joined: usize,
    /// Tracks that left it, whose positive examples were withdrawn.
    pub left: usize,
    /// Members holding a partly or negative fit for the label.
    pub conflicts: Vec<TrackId>,
    /// The playlist is gone from the home.
    pub orphaned: bool,
}

impl TrainingPlaylistChange {
    pub fn changed(&self) -> bool {
        self.joined > 0 || self.left > 0 || self.orphaned
    }
}

/// Reconcile every training playlist against `snapshot`. `catalog_ids` maps
/// each present home track to its catalog track.
pub fn reconcile_all(
    conn: &Connection,
    snapshot: &HomeSnapshot,
    catalog_ids: &HashMap<HomeTrackId, TrackId>,
) -> Result<Vec<TrainingPlaylistChange>> {
    let mut changes = Vec::new();
    for training in HomeRepository::new(conn).training_playlists()? {
        let members = snapshot
            .playlists
            .iter()
            .find(|p| p.id == training.playlist)
            .map(|p| &p.members);
        let change = match members {
            Some(members) => reconcile(conn, &training, members, catalog_ids)?,
            None => orphan(conn, &training)?,
        };
        HomeRepository::new(conn).record_joined(&change.label, change.joined)?;
        changes.push(change);
    }
    Ok(changes)
}

/// Withdraw every positive example a training playlist's membership holds
/// and forget its snapshot. Returns how many were withdrawn.
pub fn withdraw_membership(
    conn: &Connection,
    label: &str,
    playlist: &HomePlaylistId,
) -> Result<usize> {
    let homes = HomeRepository::new(conn);
    let mut withdrawn = 0;
    for member in homes.synced_members(playlist)? {
        if let Some(track_id) = catalog_track(conn, &member)? {
            withdrawn += CatalogRepository::new(conn).withdraw_positive(track_id, label)? as usize;
        }
    }
    homes.replace_synced_members(playlist, &BTreeSet::new())?;
    Ok(withdrawn)
}

fn reconcile(
    conn: &Connection,
    training: &TrainingPlaylist,
    members: &[HomeTrackId],
    catalog_ids: &HashMap<HomeTrackId, TrackId>,
) -> Result<TrainingPlaylistChange> {
    let homes = HomeRepository::new(conn);
    let catalog = CatalogRepository::new(conn);
    let label = &training.label;
    let previous = homes.synced_members(&training.playlist)?;
    let current: BTreeSet<HomeTrackId> = members
        .iter()
        .filter(|m| catalog_ids.contains_key(*m))
        .cloned()
        .collect();
    let mut change = TrainingPlaylistChange {
        label: label.clone(),
        ..Default::default()
    };

    for member in &current {
        if catalog.hold_membership(catalog_ids[member], label)? == Membership::Conflict {
            change.conflicts.push(catalog_ids[member]);
        }
    }
    change.joined = current.difference(&previous).count();

    // A member absent from the home keeps its place until it returns, so a
    // restored track comes back with its labels.
    let mut kept_while_absent = BTreeSet::new();
    for gone in previous.difference(&current) {
        match catalog_ids.get(gone) {
            Some(&track_id) => {
                catalog.withdraw_positive(track_id, label)?;
                change.left += 1;
            }
            None => {
                kept_while_absent.insert(gone.clone());
            }
        }
    }

    homes.replace_synced_members(
        &training.playlist,
        &current.union(&kept_while_absent).cloned().collect(),
    )?;
    homes.set_orphaned(label, false)?;
    Ok(change)
}

fn orphan(conn: &Connection, training: &TrainingPlaylist) -> Result<TrainingPlaylistChange> {
    let left = withdraw_membership(conn, &training.label, &training.playlist)?;
    HomeRepository::new(conn).set_orphaned(&training.label, true)?;
    Ok(TrainingPlaylistChange {
        label: training.label.clone(),
        left,
        orphaned: true,
        ..Default::default()
    })
}

/// The catalog track for a home ID, present or not.
fn catalog_track(conn: &Connection, home_id: &HomeTrackId) -> Result<Option<TrackId>> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row(
            "SELECT id FROM tracks WHERE home_track_id = ?1",
            [&home_id.0],
            |row| row.get(0),
        )
        .optional()?)
}

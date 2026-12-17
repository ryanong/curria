//! Persistence for the home library choice, the training-playlist links, and
//! the membership each training playlist had at the last sync.

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::BTreeSet;

use crate::catalog::home::{HomeLocation, HomePlaylistId, HomeTrackId};

/// A label kept in step with a playlist in the home.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrainingPlaylist {
    pub label: String,
    pub playlist: HomePlaylistId,
    /// The playlist was gone from the home at the last sync.
    pub orphaned: bool,
}

pub struct HomeRepository<'a> {
    conn: &'a Connection,
}

impl<'a> HomeRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn home(&self) -> Result<Option<HomeLocation>> {
        let stored: Option<String> = self
            .conn
            .query_row("SELECT location FROM home WHERE id = 1", [], |row| {
                row.get(0)
            })
            .optional()?;
        stored
            .map(|json| serde_json::from_str(&json).context("Stored home location is unreadable"))
            .transpose()
    }

    pub fn set_home(&self, location: &HomeLocation) -> Result<()> {
        self.conn.execute(
            "INSERT INTO home (id, kind, location, chosen_at) VALUES (1, ?1, ?2, datetime('now'))
             ON CONFLICT(id) DO UPDATE SET kind = ?1, location = ?2, chosen_at = datetime('now'),
                 read_at = NULL",
            params![location.kind(), serde_json::to_string(location)?],
        )?;
        Ok(())
    }

    /// Note that the home was read just now.
    pub fn record_read(&self) -> Result<()> {
        self.conn
            .execute("UPDATE home SET read_at = datetime('now')", [])?;
        Ok(())
    }

    pub fn training_playlists(&self) -> Result<Vec<TrainingPlaylist>> {
        let mut stmt = self.conn.prepare(
            "SELECT label, home_playlist_id, orphaned FROM training_playlists ORDER BY label",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(TrainingPlaylist {
                label: row.get(0)?,
                playlist: HomePlaylistId(row.get(1)?),
                orphaned: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn link(&self, label: &str, playlist: &HomePlaylistId) -> Result<()> {
        self.conn.execute(
            "INSERT INTO training_playlists (label, home_playlist_id) VALUES (?1, ?2)",
            params![label, playlist.0],
        )?;
        Ok(())
    }

    /// Remove a label's link and the membership snapshot kept for it.
    pub fn unlink(&self, label: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM playlist_members WHERE home_playlist_id =
                 (SELECT home_playlist_id FROM training_playlists WHERE label = ?1)",
            [label],
        )?;
        self.conn
            .execute("DELETE FROM training_playlists WHERE label = ?1", [label])?;
        Ok(())
    }

    pub fn set_orphaned(&self, label: &str, orphaned: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE training_playlists SET orphaned = ?2 WHERE label = ?1",
            params![label, orphaned],
        )?;
        Ok(())
    }

    /// The members a playlist had at the last sync.
    pub fn synced_members(&self, playlist: &HomePlaylistId) -> Result<BTreeSet<HomeTrackId>> {
        let mut stmt = self
            .conn
            .prepare("SELECT home_track_id FROM playlist_members WHERE home_playlist_id = ?1")?;
        let rows = stmt.query_map([&playlist.0], |row| Ok(HomeTrackId(row.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn replace_synced_members(
        &self,
        playlist: &HomePlaylistId,
        members: &BTreeSet<HomeTrackId>,
    ) -> Result<()> {
        self.conn.execute(
            "DELETE FROM playlist_members WHERE home_playlist_id = ?1",
            [&playlist.0],
        )?;
        let mut insert = self.conn.prepare(
            "INSERT INTO playlist_members (home_playlist_id, home_track_id) VALUES (?1, ?2)",
        )?;
        for member in members {
            insert.execute(params![playlist.0, member.0])?;
        }
        Ok(())
    }
}

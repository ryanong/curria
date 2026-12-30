//! Changes to the home that wait for the user's approval. Each is kept as
//! what the user meant, and is checked against the home when it is approved.

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::catalog::TrackId;
use crate::catalog::home::HomePlaylistId;
use crate::infra::db::Db;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HomeChange {
    /// Create a playlist at the top of the home with these songs, in order.
    CreatePlaylist { name: String, songs: Vec<TrackId> },
    AddToPlaylist {
        playlist: HomePlaylistId,
        /// What the playlist was called when the change was asked for.
        name: String,
        songs: Vec<TrackId>,
    },
    /// Give a song in the home the genre its file has.
    SetGenre {
        song: TrackId,
        /// What the song was called when the change was found.
        title: String,
        genre: String,
    },
    /// Give a song with no BPM in the home the tempo the user set, or its
    /// measured one, or correct one curria wrote.
    SetBpm {
        song: TrackId,
        /// What the song was called when the change was queued.
        title: String,
        bpm: u32,
        /// Absent, as is `replaces`, from changes queued by older versions.
        #[serde(default)]
        is_estimate: bool,
        /// The BPM curria wrote before, for a correction.
        #[serde(default)]
        replaces: Option<u32>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ChangeId(pub i64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingChange {
    pub id: ChangeId,
    pub change: HomeChange,
    /// Why it was not written when it was last approved.
    pub problem: Option<String>,
    /// Some of it is in the home already, so approving it again may repeat that.
    pub partly_written: bool,
}

/// The list of waiting changes. Nothing here reads or writes the home.
pub struct WaitingChanges<'a> {
    conn: &'a Connection,
}

impl<'a> WaitingChanges<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self::over(db.conn())
    }

    /// Over a connection the caller may hold a transaction on.
    pub(crate) fn over(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn queue(&self, change: &HomeChange) -> Result<ChangeId> {
        if let HomeChange::CreatePlaylist { name, .. } = change
            && name.trim().is_empty()
        {
            bail!("A playlist needs a name");
        }
        self.conn.execute(
            "INSERT INTO waiting_changes (change) VALUES (?1)",
            [serde_json::to_string(change)?],
        )?;
        Ok(ChangeId(self.conn.last_insert_rowid()))
    }

    /// Every waiting change, oldest first.
    pub fn list(&self) -> Result<Vec<WaitingChange>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, change, problem, partly_written FROM waiting_changes ORDER BY id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                ChangeId(row.get(0)?),
                row.get::<_, String>(1)?,
                row.get(2)?,
                row.get(3)?,
            ))
        })?;
        rows.map(|row| {
            let (id, change, problem, partly_written) = row?;
            Ok(WaitingChange {
                id,
                change: serde_json::from_str(&change)
                    .context("A stored waiting change is unreadable")?,
                problem,
                partly_written,
            })
        })
        .collect()
    }

    /// Have the change with this id say this instead, in its place in the list.
    pub(crate) fn replace(&self, id: ChangeId, change: &HomeChange) -> Result<()> {
        self.conn.execute(
            "UPDATE waiting_changes SET change = ?2 WHERE id = ?1",
            params![id.0, serde_json::to_string(change)?],
        )?;
        Ok(())
    }

    /// Forget a change that has been written or is no longer wanted.
    pub fn discard(&self, id: ChangeId) -> Result<()> {
        self.conn
            .execute("DELETE FROM waiting_changes WHERE id = ?1", [id.0])?;
        Ok(())
    }

    pub(super) fn record_problem(&self, change: &WaitingChange) -> Result<()> {
        self.conn.execute(
            "UPDATE waiting_changes SET problem = ?2, partly_written = ?3 WHERE id = ?1",
            params![change.id.0, change.problem, change.partly_written],
        )?;
        Ok(())
    }
}

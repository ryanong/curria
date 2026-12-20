//! Songs waiting for their file genre to be rewritten. Every label change
//! queues its song; a write that fails stays queued for the next try.

use anyhow::Result;
use rusqlite::{Connection, params};

use crate::catalog::TrackId;

pub struct GenreWriteQueue<'a> {
    conn: &'a Connection,
}

impl<'a> GenreWriteQueue<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Queue a song, forgetting why an earlier try failed.
    pub fn enqueue(&self, track_id: TrackId) -> Result<()> {
        self.conn.execute(
            "INSERT INTO pending_genre_writes (track_id) VALUES (?1)
             ON CONFLICT (track_id) DO UPDATE SET problem = NULL",
            [track_id],
        )?;
        Ok(())
    }

    /// Songs never tried since they were queued, oldest first.
    pub fn untried(&self) -> Result<Vec<TrackId>> {
        self.query("SELECT track_id FROM pending_genre_writes WHERE problem IS NULL ORDER BY queued_at, rowid")
    }

    /// Every queued song, failed ones included, oldest first.
    pub fn all(&self) -> Result<Vec<TrackId>> {
        self.query("SELECT track_id FROM pending_genre_writes ORDER BY queued_at, rowid")
    }

    pub fn done(&self, track_id: TrackId) -> Result<()> {
        self.conn.execute(
            "DELETE FROM pending_genre_writes WHERE track_id = ?1",
            [track_id],
        )?;
        Ok(())
    }

    pub fn failed(&self, track_id: TrackId, problem: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE pending_genre_writes SET problem = ?2 WHERE track_id = ?1",
            params![track_id, problem],
        )?;
        Ok(())
    }

    fn query(&self, sql: &str) -> Result<Vec<TrackId>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

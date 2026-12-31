//! Storage for sound tags: saved terms with their lines, their last written
//! members, the songs switched by hand, and cached term embeddings.

use std::collections::{BTreeSet, HashMap};

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::TrackId;
use crate::embedding::repository::{blob_to_embedding, embedding_to_blob};

/// Bump when the text encoder changes, so cached term embeddings are redone.
pub const TERM_EMBEDDING_VERSION: i64 = 2;

pub struct SoundTagRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SoundTagRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn conn(&self) -> &Connection {
        self.conn
    }

    /// Saved terms, oldest first.
    pub fn saved(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT term FROM sound_tags ORDER BY saved_at, rowid")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Saved terms, the one switched latest first. One never switched, or
    /// only before switches were dated, counts from when it was saved.
    pub fn switched_latest_first(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT sound_tags.term
             FROM sound_tags
             LEFT JOIN sound_tag_switches switches ON switches.term = sound_tags.term
             GROUP BY sound_tags.term
             ORDER BY COALESCE(MAX(switches.switched_at), sound_tags.saved_at) DESC,
                      sound_tags.rowid DESC",
        )?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The likeness at which a saved term's line stands.
    pub fn threshold(&self, term: &str) -> Result<Option<f32>> {
        Ok(self
            .conn
            .query_row(
                "SELECT threshold FROM sound_tags WHERE term = ?1",
                [term],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn save(&self, term: &str, threshold: f32) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sound_tags (term, threshold) VALUES (?1, ?2)",
            params![term, threshold],
        )?;
        Ok(())
    }

    pub fn move_line(&self, term: &str, threshold: f32) -> Result<()> {
        self.conn.execute(
            "UPDATE sound_tags SET threshold = ?2 WHERE term = ?1",
            params![term, threshold],
        )?;
        Ok(())
    }

    /// Forget a saved term and its members. Switches are kept for good.
    pub fn remove(&self, term: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM sound_tags WHERE term = ?1", [term])?;
        Ok(())
    }

    /// The songs `term` had when its members were last recorded.
    pub fn members(&self, term: &str) -> Result<BTreeSet<TrackId>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id FROM sound_tag_members WHERE term = ?1")?;
        let rows = stmt.query_map([term], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The saved terms whose recorded members include `track_id`.
    pub fn terms_of(&self, track_id: TrackId) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT term FROM sound_tag_members WHERE track_id = ?1 ORDER BY term")?;
        let rows = stmt.query_map([track_id], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The saved terms each song has as last recorded, switches by hand
    /// applied. Songs with none are left out.
    pub fn terms_by_song(&self) -> Result<HashMap<TrackId, Vec<String>>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, term FROM sound_tag_members ORDER BY term")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut terms: HashMap<TrackId, Vec<String>> = HashMap::new();
        for row in rows {
            let (track_id, term) = row?;
            terms.entry(track_id).or_default().push(term);
        }
        Ok(terms)
    }

    pub fn replace_members(&self, term: &str, members: &BTreeSet<TrackId>) -> Result<()> {
        self.conn
            .execute("DELETE FROM sound_tag_members WHERE term = ?1", [term])?;
        let mut stmt = self
            .conn
            .prepare("INSERT INTO sound_tag_members (term, track_id) VALUES (?1, ?2)")?;
        for track_id in members {
            stmt.execute(params![term, track_id])?;
        }
        Ok(())
    }

    /// Songs switched on (`true`) or off (`false`) for `term` by hand.
    pub fn switches(&self, term: &str) -> Result<HashMap<TrackId, bool>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, is_on FROM sound_tag_switches WHERE term = ?1")?;
        let rows = stmt.query_map([term], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn switch(&self, term: &str, track_id: TrackId, is_on: bool) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sound_tag_switches (term, track_id, is_on, switched_at)
             VALUES (?1, ?2, ?3, datetime('now'))
             ON CONFLICT (term, track_id)
             DO UPDATE SET is_on = excluded.is_on, switched_at = excluded.switched_at",
            params![term, track_id, is_on],
        )?;
        Ok(())
    }

    /// Forget a switch, so the song has the sound by its likeness again.
    pub fn remove_switch(&self, term: &str, track_id: TrackId) -> Result<()> {
        self.conn.execute(
            "DELETE FROM sound_tag_switches WHERE term = ?1 AND track_id = ?2",
            params![term, track_id],
        )?;
        Ok(())
    }

    pub fn term_embedding(&self, term: &str) -> Result<Option<Vec<f32>>> {
        Ok(self
            .conn
            .query_row(
                "SELECT embedding FROM sound_term_embeddings WHERE term = ?1 AND version = ?2",
                params![term, TERM_EMBEDDING_VERSION],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?
            .map(|blob| blob_to_embedding(&blob)))
    }

    pub fn store_term_embedding(&self, term: &str, embedding: &[f32]) -> Result<()> {
        self.conn.execute(
            "INSERT INTO sound_term_embeddings (term, version, embedding) VALUES (?1, ?2, ?3)
             ON CONFLICT (term) DO UPDATE SET version = excluded.version, embedding = excluded.embedding",
            params![term, TERM_EMBEDDING_VERSION, embedding_to_blob(embedding)],
        )?;
        Ok(())
    }
}

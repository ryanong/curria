//! Persistence for journeys. Each save replaces the whole journey, so there is
//! never a half-saved order.

use anyhow::{Context, Result, anyhow};
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::TrackId;
use crate::journeys::journey::{Journey, JourneyId, Section};

/// A journey's name, for choosing one to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JourneyEntry {
    pub id: JourneyId,
    pub name: String,
}

pub struct JourneyRepository<'a> {
    conn: &'a Connection,
}

impl<'a> JourneyRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Start a journey with the first sections, and store it. Call inside a
    /// transaction, so a journey is never stored without its sections.
    pub fn create(&self, name: &str) -> Result<Journey> {
        let mut journey = Journey::new(JourneyId(0), "untitled");
        journey.rename(name)?;
        self.conn.execute(
            "INSERT INTO journeys (name) VALUES (?1)",
            params![journey.name],
        )?;
        journey.id = JourneyId(self.conn.last_insert_rowid());
        self.write_sections(&journey)?;
        Ok(journey)
    }

    /// Replace the stored journey with this one. Call inside a transaction.
    pub fn replace(&self, journey: &Journey) -> Result<()> {
        let updated = self.conn.execute(
            "UPDATE journeys SET name = ?2 WHERE id = ?1",
            params![journey.id.0, journey.name],
        )?;
        if updated == 0 {
            return Err(anyhow!("Journey {} is not stored", journey.id.0));
        }
        self.conn.execute(
            "DELETE FROM journey_songs WHERE journey_id = ?1",
            params![journey.id.0],
        )?;
        self.conn.execute(
            "DELETE FROM journey_sections WHERE journey_id = ?1",
            params![journey.id.0],
        )?;
        self.write_sections(journey)
    }

    /// Every journey, oldest first.
    pub fn list(&self) -> Result<Vec<JourneyEntry>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name FROM journeys ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok(JourneyEntry {
                id: JourneyId(row.get(0)?),
                name: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn open(&self, id: JourneyId) -> Result<Journey> {
        let name: String = self
            .conn
            .query_row(
                "SELECT name FROM journeys WHERE id = ?1",
                params![id.0],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| anyhow!("Journey {} is not stored", id.0))?;
        let sections = self.read_sections(id)?;
        if sections.is_empty() {
            return Err(anyhow!("Journey '{name}' has no section"));
        }
        Ok(Journey::with_sections(id, &name, sections))
    }

    pub fn delete(&self, id: JourneyId) -> Result<()> {
        self.conn
            .execute("DELETE FROM journeys WHERE id = ?1", params![id.0])?;
        Ok(())
    }

    fn write_sections(&self, journey: &Journey) -> Result<()> {
        let mut section_stmt = self.conn.prepare(
            "INSERT INTO journey_sections (journey_id, position, name) VALUES (?1, ?2, ?3)",
        )?;
        let mut song_stmt = self.conn.prepare(
            "INSERT INTO journey_songs (journey_id, section, position, track_id)
             VALUES (?1, ?2, ?3, ?4)",
        )?;
        for (position, section) in (0_i64..).zip(journey.sections()) {
            section_stmt.execute(params![journey.id.0, position, section.name])?;
            for (index, song) in (0_i64..).zip(&section.songs) {
                song_stmt
                    .execute(params![journey.id.0, position, index, song])
                    .with_context(|| format!("Failed to store song {song} in the journey"))?;
            }
        }
        Ok(())
    }

    fn read_sections(&self, id: JourneyId) -> Result<Vec<Section>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM journey_sections WHERE journey_id = ?1 ORDER BY position")?;
        let names = stmt.query_map(params![id.0], |row| row.get::<_, String>(0))?;
        let mut sections: Vec<Section> = names
            .map(|name| {
                Ok(Section {
                    name: name?,
                    songs: Vec::new(),
                })
            })
            .collect::<rusqlite::Result<_>>()?;
        let mut stmt = self.conn.prepare(
            "SELECT section, track_id FROM journey_songs
             WHERE journey_id = ?1 ORDER BY section, position",
        )?;
        let songs = stmt.query_map(params![id.0], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, TrackId>(1)?))
        })?;
        for song in songs {
            let (section, track) = song?;
            sections
                .get_mut(usize::try_from(section)?)
                .ok_or_else(|| anyhow!("A song of journey {} has no section", id.0))?
                .songs
                .push(track);
        }
        Ok(sections)
    }
}

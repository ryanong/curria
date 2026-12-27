//! Persistence for sets. Each save replaces the whole set, so there is
//! never a half-saved order.

use anyhow::{Context, Result, anyhow};
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::TrackId;
use crate::sets::folders::FolderId;
use crate::sets::set::{Section, Set, SetId};

/// A set's name and size, for choosing one to open.
#[derive(Debug, Clone, PartialEq)]
pub struct SetEntry {
    pub id: SetId,
    pub name: String,
    /// The folder it is in, or none when it is outside any.
    pub folder: Option<FolderId>,
    pub song_count: usize,
    /// Songs of unknown length count as none.
    pub length_secs: f64,
    /// Its songs, in no order.
    pub songs: Vec<TrackId>,
}

/// Where a song sits in one set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongPlace {
    pub set: SetId,
    pub set_name: String,
    pub section: String,
    /// Counted from 1 within the section.
    pub place: usize,
}

pub struct SetRepository<'a> {
    conn: &'a Connection,
}

impl<'a> SetRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Start a set with the first sections, and store it outside any folder. Call inside a
    /// transaction, so a set is never stored without its sections.
    pub fn create(&self, name: &str) -> Result<Set> {
        let mut set = Set::new(SetId(0), "untitled");
        set.rename(name)?;
        self.conn.execute(
            "INSERT INTO sets (name, updated_at) VALUES (?1, datetime('now'))",
            params![set.name],
        )?;
        set.id = SetId(self.conn.last_insert_rowid());
        self.write_sections(&set)?;
        Ok(set)
    }

    /// Replace the stored set with this one. Call inside a transaction.
    pub fn replace(&self, set: &Set) -> Result<()> {
        let updated = self.conn.execute(
            "UPDATE sets SET name = ?2, updated_at = datetime('now') WHERE id = ?1",
            params![set.id.0, set.name],
        )?;
        if updated == 0 {
            return Err(anyhow!("Set {} is not stored", set.id.0));
        }
        self.conn
            .execute("DELETE FROM set_songs WHERE set_id = ?1", params![set.id.0])?;
        self.conn.execute(
            "DELETE FROM set_sections WHERE set_id = ?1",
            params![set.id.0],
        )?;
        self.write_sections(set)
    }

    /// Every set, oldest first.
    pub fn list(&self) -> Result<Vec<SetEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT sets.id, sets.name, COUNT(tracks.id), COALESCE(SUM(tracks.duration_secs), 0),
                    sets.folder_id
             FROM sets
             LEFT JOIN set_songs ON set_songs.set_id = sets.id
             LEFT JOIN tracks ON tracks.id = set_songs.track_id
             GROUP BY sets.id
             ORDER BY sets.id",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SetEntry {
                id: SetId(row.get(0)?),
                name: row.get(1)?,
                song_count: usize::try_from(row.get::<_, i64>(2)?).unwrap_or(0),
                length_secs: row.get(3)?,
                folder: row.get::<_, Option<i64>>(4)?.map(FolderId),
                songs: Vec::new(),
            })
        })?;
        let mut entries: Vec<SetEntry> = rows.collect::<rusqlite::Result<_>>()?;
        for entry in &mut entries {
            entry.songs = self.song_ids(entry.id)?;
        }
        Ok(entries)
    }

    /// Every set, the one saved latest first.
    pub fn changed_latest_first(&self) -> Result<Vec<SetId>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM sets ORDER BY updated_at DESC, id DESC")?;
        let rows = stmt.query_map([], |row| Ok(SetId(row.get(0)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn song_ids(&self, id: SetId) -> Result<Vec<TrackId>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id FROM set_songs WHERE set_id = ?1")?;
        let rows = stmt.query_map(params![id.0], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every place the song has in a set, oldest set first.
    pub fn places_of(&self, song: TrackId) -> Result<Vec<SongPlace>> {
        let mut stmt = self.conn.prepare(
            "SELECT sets.id, sets.name, set_sections.name,
                    (SELECT COUNT(*) FROM set_songs earlier
                     WHERE earlier.set_id = set_songs.set_id
                       AND earlier.section = set_songs.section
                       AND earlier.position < set_songs.position)
             FROM set_songs
             JOIN sets ON sets.id = set_songs.set_id
             JOIN set_sections ON set_sections.set_id = set_songs.set_id
                AND set_sections.position = set_songs.section
             WHERE set_songs.track_id = ?1
             ORDER BY sets.id, set_songs.section, set_songs.position",
        )?;
        let rows = stmt.query_map(params![song], |row| {
            Ok(SongPlace {
                set: SetId(row.get(0)?),
                set_name: row.get(1)?,
                section: row.get(2)?,
                place: usize::try_from(row.get::<_, i64>(3)?).unwrap_or(0) + 1,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn open(&self, id: SetId) -> Result<Set> {
        let name: String = self
            .conn
            .query_row(
                "SELECT name FROM sets WHERE id = ?1",
                params![id.0],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| anyhow!("Set {} is not stored", id.0))?;
        let sections = self.read_sections(id)?;
        if sections.is_empty() {
            return Err(anyhow!("Set '{name}' has no section"));
        }
        Ok(Set::with_sections(id, &name, sections))
    }

    pub fn is_stored(&self, id: SetId) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM sets WHERE id = ?1",
                params![id.0],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    pub fn delete(&self, id: SetId) -> Result<()> {
        self.conn
            .execute("DELETE FROM sets WHERE id = ?1", params![id.0])?;
        Ok(())
    }

    fn write_sections(&self, set: &Set) -> Result<()> {
        let mut section_stmt = self
            .conn
            .prepare("INSERT INTO set_sections (set_id, position, name) VALUES (?1, ?2, ?3)")?;
        let mut song_stmt = self.conn.prepare(
            "INSERT INTO set_songs (set_id, section, position, track_id)
             VALUES (?1, ?2, ?3, ?4)",
        )?;
        for (position, section) in (0_i64..).zip(set.sections()) {
            section_stmt.execute(params![set.id.0, position, section.name])?;
            for (index, song) in (0_i64..).zip(&section.songs) {
                song_stmt
                    .execute(params![set.id.0, position, index, song])
                    .with_context(|| format!("Failed to store song {song} in the set"))?;
            }
        }
        Ok(())
    }

    fn read_sections(&self, id: SetId) -> Result<Vec<Section>> {
        let mut stmt = self
            .conn
            .prepare("SELECT name FROM set_sections WHERE set_id = ?1 ORDER BY position")?;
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
            "SELECT section, track_id FROM set_songs
             WHERE set_id = ?1 ORDER BY section, position",
        )?;
        let songs = stmt.query_map(params![id.0], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, TrackId>(1)?))
        })?;
        for song in songs {
            let (section, track) = song?;
            sections
                .get_mut(usize::try_from(section)?)
                .ok_or_else(|| anyhow!("A song of set {} has no section", id.0))?
                .songs
                .push(track);
        }
        Ok(sections)
    }
}

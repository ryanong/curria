//! Persistence for the tempos the user set, measured tempos, the check that
//! unlocks writing, and the BPMs curria has written to the home.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;

use crate::catalog::TrackId;
use crate::catalog::repository::PRESENT_IN_HOME;
use crate::embedding::repository::blob_to_embedding;
use crate::song_tempo::grade::{Grade, MeasuredTempo};
use crate::song_tempo::measure_tempo::TEMPO_VERSION;
use crate::song_tempo::neighbour_vote::Voter;
use crate::song_tempo::shown_tempo::{ShownBpm, TempoSources, WrittenBpm};

/// The result of the last check of sure tempos against file BPMs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoCheck {
    pub songs: i64,
    pub agreeing: i64,
    pub version: i64,
}

pub struct TempoRepository<'a> {
    conn: &'a Connection,
}

impl<'a> TempoRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Songs in the home that can vote: they have a listening embedding, and a
    /// tempo the user set or a BPM from their file or home that curria did not
    /// write, or that has changed since it did. The user's comes first.
    pub fn voters(&self) -> Result<Vec<Voter>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT t.id, e.mean_embedding, COALESCE(c.bpm, t.bpm), c.bpm IS NOT NULL
             FROM tracks t
             JOIN track_embeddings e ON e.track_id = t.id
             LEFT JOIN chosen_tempos c ON c.track_id = t.id
             WHERE {PRESENT_IN_HOME}
               AND (c.bpm IS NOT NULL
                    OR (t.bpm > 0 AND NOT EXISTS (
                        SELECT 1 FROM written_bpms w
                        WHERE w.track_id = t.id AND w.bpm = t.bpm)))"
        ))?;
        let rows = stmt.query_map([], |row| {
            let blob: Vec<u8> = row.get(1)?;
            Ok(Voter {
                track_id: row.get(0)?,
                embedding: blob_to_embedding(&blob),
                bpm: row.get(2)?,
                is_chosen: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn choose(&self, track_id: TrackId, bpm: u32) -> Result<()> {
        self.conn.execute(
            "INSERT INTO chosen_tempos (track_id, bpm) VALUES (?1, ?2)
             ON CONFLICT(track_id) DO UPDATE SET bpm = excluded.bpm, chosen_at = datetime('now')",
            params![track_id, bpm],
        )?;
        Ok(())
    }

    pub(super) fn forget_chosen(&self, track_id: TrackId) -> Result<()> {
        self.conn
            .execute("DELETE FROM chosen_tempos WHERE track_id = ?1", [track_id])?;
        Ok(())
    }

    /// Every tempo the user set, by song.
    pub fn chosen(&self) -> Result<HashMap<TrackId, u32>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, bpm FROM chosen_tempos")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Replace every stored measured tempo with these, in one transaction.
    pub fn replace_all(&self, tempos: &[(TrackId, MeasuredTempo)], version: i64) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("DELETE FROM measured_tempo", [])?;
        {
            let mut insert = tx.prepare(
                "INSERT INTO measured_tempo (track_id, bpm, grade, version) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (track_id, tempo) in tempos {
                insert.execute(params![track_id, tempo.bpm, tempo.grade.as_str(), version])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Every stored measured tempo, by song. "None" from an older version is
    /// left out: it may only mean that version was unsure.
    pub fn all(&self) -> Result<HashMap<TrackId, MeasuredTempo>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id, bpm, grade FROM measured_tempo
                 WHERE grade != 'none' OR version = ?1",
        )?;
        let mut rows = stmt.query([TEMPO_VERSION])?;
        let mut tempos = HashMap::new();
        while let Some(row) = rows.next()? {
            let grade: String = row.get(2)?;
            let tempo = MeasuredTempo {
                bpm: row.get(1)?,
                grade: Grade::parse(&grade)?,
            };
            tempos.insert(row.get(0)?, tempo);
        }
        Ok(tempos)
    }

    /// The BPM shown for every song, by song.
    pub fn shown(&self) -> Result<HashMap<TrackId, ShownBpm>> {
        let chosen = self.chosen()?;
        let written = self.written()?;
        let measured = self.all()?;
        let mut stmt = self.conn.prepare("SELECT id, bpm FROM tracks")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut shown = HashMap::new();
        for row in rows {
            let (track_id, file_bpm): (TrackId, Option<f64>) = row?;
            let sources = TempoSources {
                chosen: chosen.get(&track_id).copied(),
                file_bpm,
                written: written.get(&track_id).copied(),
                measured: measured.get(&track_id).copied(),
            };
            shown.insert(track_id, ShownBpm::of(sources));
        }
        Ok(shown)
    }

    pub fn save_check(&self, check: TempoCheck) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tempo_check (id, songs, agreeing, version) VALUES (1, ?1, ?2, ?3)
             ON CONFLICT(id) DO UPDATE SET
                songs = excluded.songs, agreeing = excluded.agreeing,
                version = excluded.version, checked_at = datetime('now')",
            params![check.songs, check.agreeing, check.version],
        )?;
        Ok(())
    }

    pub fn check(&self) -> Result<Option<TempoCheck>> {
        Ok(self
            .conn
            .query_row(
                "SELECT songs, agreeing, version FROM tempo_check WHERE id = 1",
                [],
                |row| {
                    Ok(TempoCheck {
                        songs: row.get(0)?,
                        agreeing: row.get(1)?,
                        version: row.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    /// Remember that curria gave this song this BPM in the home.
    pub fn record_written(&self, track_id: TrackId, written: WrittenBpm) -> Result<()> {
        self.conn.execute(
            "INSERT INTO written_bpms (track_id, bpm, is_estimate) VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET
                bpm = excluded.bpm, is_estimate = excluded.is_estimate,
                written_at = datetime('now')",
            params![track_id, written.bpm, written.is_estimate],
        )?;
        Ok(())
    }

    /// The BPM curria last gave each song in the home, by song.
    pub fn written(&self) -> Result<HashMap<TrackId, WrittenBpm>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, bpm, is_estimate FROM written_bpms")?;
        let rows = stmt.query_map([], |row| {
            let written = WrittenBpm {
                bpm: row.get(1)?,
                is_estimate: row.get(2)?,
            };
            Ok((row.get(0)?, written))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

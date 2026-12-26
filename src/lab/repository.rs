//! Persistence for research-only tables: `tempo_reference`, `holdout` and
//! `audit_subset`. Nothing in the classifier or search path reads them.

use anyhow::Result;
use rusqlite::{Connection, params};

use crate::catalog::TrackId;
use crate::infra::migrations::helpers::table_exists;

/// Tempo values a different analyser committed to, for scoring ours against.
///
/// Validation data, held separately from computed features so there is no path
/// by which a reference value can be mistaken for one of ours. At least one of
/// the two tempos is present.
#[derive(Debug, Clone)]
pub struct TempoReference {
    pub track_id: TrackId,
    /// From the file's BPM tag. Rounded to an integer in this library.
    pub tag_bpm: Option<f64>,
    /// From Traktor's beatgrid. Not rounded.
    pub traktor_bpm: Option<f64>,
}

/// Reads and writes the lab tables over a borrowed connection.
pub struct LabRepository<'a> {
    conn: &'a Connection,
}

impl<'a> LabRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Record the reference tempos available for a track.
    pub fn upsert_tempo_reference(
        &self,
        track_id: TrackId,
        tag_bpm: Option<f64>,
        traktor_bpm: Option<f64>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tempo_reference (track_id, tag_bpm, traktor_bpm)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET
                tag_bpm     = excluded.tag_bpm,
                traktor_bpm = excluded.traktor_bpm,
                updated_at  = datetime('now')",
            params![track_id, tag_bpm, traktor_bpm],
        )?;
        Ok(())
    }

    /// Every track with at least one reference tempo.
    pub fn tempo_reference(&self) -> Result<Vec<TempoReference>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id, tag_bpm, traktor_bpm
             FROM tempo_reference
             WHERE tag_bpm IS NOT NULL OR traktor_bpm IS NOT NULL",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(TempoReference {
                track_id: row.get(0)?,
                tag_bpm: row.get(1)?,
                traktor_bpm: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The held-out split recorded by `eliminate-feature-confounds`, when the
    /// database has one. Empty when the `holdout` table does not exist, so
    /// callers can fall back to a deterministic split.
    pub fn holdout_paths(&self) -> Result<Vec<String>> {
        if !table_exists(self.conn, "holdout")? {
            return Ok(Vec::new());
        }
        let mut stmt = self.conn.prepare("SELECT path FROM holdout")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Replace the reserved audit subset with the given track ids.
    ///
    /// The ids must already have been drawn uniformly at random from the
    /// labeled pool by the caller (see
    /// [`crate::modeling::readiness::audit::audit_subset_indices`]); this only
    /// persists them so the reservation survives across runs. Several
    /// statements; run it inside a transaction.
    pub fn reserve_audit_subset(&self, track_ids: &[TrackId]) -> Result<()> {
        self.conn.execute("DELETE FROM audit_subset", [])?;
        let mut stmt = self
            .conn
            .prepare("INSERT INTO audit_subset (track_id) VALUES (?1)")?;
        for id in track_ids {
            stmt.execute(params![id])?;
        }
        Ok(())
    }

    /// The reserved audit subset's track ids.
    pub fn audit_subset(&self) -> Result<Vec<TrackId>> {
        let mut stmt = self.conn.prepare("SELECT track_id FROM audit_subset")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

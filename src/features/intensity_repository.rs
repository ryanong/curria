//! Persistence for `intensity_curves`: one curve per track, with
//! what sets its level, under its own version.

use anyhow::{Context, Result, anyhow};
use rusqlite::{Connection, OptionalExtension, Row, params};
use std::collections::HashMap;

use crate::catalog::repository::{AUDIO_SOURCE_COLUMNS, PRESENT_IN_HOME, row_to_audio_source};
use crate::catalog::{AudioSource, TrackId};
use crate::features::intensity::{INTENSITY_VERSION, IntensityCurve};
use crate::features::intensity_level::{LevelIngredients, MeasuredIntensity};
use crate::infra::reanalysis_requests::ANALYSIS_REQUESTED;

/// Reads and writes measured intensity over a borrowed connection.
pub struct IntensityRepository<'a> {
    conn: &'a Connection,
}

impl<'a> IntensityRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Store one track's measured intensity, replacing any existing one.
    pub fn write(
        &self,
        track_id: TrackId,
        measured: &MeasuredIntensity,
        version: i64,
    ) -> Result<()> {
        let level = measured.ingredients();
        self.conn.execute(
            "INSERT INTO intensity_curves
                (track_id, version, curve, percussive, onsets, crest_factor)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(track_id) DO UPDATE SET
                version      = excluded.version,
                curve        = excluded.curve,
                percussive   = excluded.percussive,
                onsets       = excluded.onsets,
                crest_factor = excluded.crest_factor,
                created_at   = datetime('now')",
            params![
                track_id,
                version,
                serde_json::to_string(measured.uncorrected_curve().parts().as_slice())?,
                level.percussive,
                level.onsets,
                level.crest_factor,
            ],
        )?;
        Ok(())
    }

    /// The current measured intensity of a batch of tracks. A track that has
    /// none, or only one on an older scale, is absent from the map.
    pub fn for_tracks(&self, tracks: &[TrackId]) -> Result<HashMap<TrackId, MeasuredIntensity>> {
        let mut stmt = self.conn.prepare(
            "SELECT curve, percussive, onsets, crest_factor
             FROM intensity_curves WHERE track_id = ?1 AND version = ?2",
        )?;
        let mut measured = HashMap::new();
        for &track in tracks {
            let stored: Option<(String, LevelIngredients)> = stmt
                .query_row(params![track, INTENSITY_VERSION], |row| {
                    Ok((row.get(0)?, row_to_level_ingredients(row)?))
                })
                .optional()
                .with_context(|| unreadable(track))?;
            if let Some((json, level)) = stored {
                let curve = parse_curve(&json).with_context(|| unreadable(track))?;
                measured.insert(track, MeasuredIntensity::new(curve, level));
            }
        }
        Ok(measured)
    }

    /// Tracks with no curve, one older than `version`, or one measured before
    /// the user asked to analyze every song again.
    pub fn tracks_needing_intensity(&self, version: i64) -> Result<Vec<AudioSource>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {AUDIO_SOURCE_COLUMNS}
             FROM tracks t
             LEFT JOIN intensity_curves i ON t.id = i.track_id
             WHERE {PRESENT_IN_HOME} AND (i.track_id IS NULL OR i.version < ?1
                                          OR i.created_at < {ANALYSIS_REQUESTED})"
        ))?;
        let rows = stmt.query_map(params![version], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn unreadable(track: TrackId) -> String {
    format!("Stored intensity for track {track} is unreadable")
}

fn row_to_level_ingredients(row: &Row<'_>) -> rusqlite::Result<LevelIngredients> {
    Ok(LevelIngredients {
        percussive: row.get("percussive")?,
        onsets: row.get("onsets")?,
        crest_factor: row.get("crest_factor")?,
    })
}

fn parse_curve(json: &str) -> Result<IntensityCurve> {
    let parts: Vec<f32> = serde_json::from_str(json)?;
    let parts = parts
        .try_into()
        .map_err(|parts: Vec<f32>| anyhow!("it has {} parts", parts.len()))?;
    Ok(IntensityCurve::new(parts))
}

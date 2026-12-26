//! Persistence for `intensity_curves`: one curve per track, under its own
//! version.

use anyhow::{Context, Result, anyhow};
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;

use crate::catalog::repository::{AUDIO_SOURCE_COLUMNS, PRESENT_IN_HOME, row_to_audio_source};
use crate::catalog::{AudioSource, TrackId};
use crate::features::intensity::{INTENSITY_VERSION, IntensityCurve};
use crate::infra::reanalysis_requests::ANALYSIS_REQUESTED;

/// Reads and writes intensity curves over a borrowed connection.
pub struct IntensityRepository<'a> {
    conn: &'a Connection,
}

impl<'a> IntensityRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Store one track's curve, replacing any existing one.
    pub fn write(&self, track_id: TrackId, curve: &IntensityCurve, version: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO intensity_curves (track_id, version, curve)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET
                version    = excluded.version,
                curve      = excluded.curve,
                created_at = datetime('now')",
            params![
                track_id,
                version,
                serde_json::to_string(curve.parts().as_slice())?
            ],
        )?;
        Ok(())
    }

    /// The current curves of a batch of tracks. A track that has none, or
    /// only one on an older scale, is absent from the map.
    pub fn for_tracks(&self, tracks: &[TrackId]) -> Result<HashMap<TrackId, IntensityCurve>> {
        let mut stmt = self
            .conn
            .prepare("SELECT curve FROM intensity_curves WHERE track_id = ?1 AND version = ?2")?;
        let mut curves = HashMap::new();
        for &track in tracks {
            let json: Option<String> = stmt
                .query_row(params![track, INTENSITY_VERSION], |row| row.get(0))
                .optional()?;
            if let Some(json) = json {
                let curve = parse_curve(&json)
                    .with_context(|| format!("Stored intensity for track {track} is unreadable"))?;
                curves.insert(track, curve);
            }
        }
        Ok(curves)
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

fn parse_curve(json: &str) -> Result<IntensityCurve> {
    let parts: Vec<f32> = serde_json::from_str(json)?;
    let parts = parts
        .try_into()
        .map_err(|parts: Vec<f32>| anyhow!("it has {} parts", parts.len()))?;
    Ok(IntensityCurve::new(parts))
}

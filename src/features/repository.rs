//! Persistence for the features context's table: `audio_features`.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::repository::{AUDIO_SOURCE_COLUMNS, PRESENT_IN_HOME, row_to_audio_source};
use crate::catalog::{AudioSource, TrackId};
use crate::features::{AudioFeatures, Mode, MusicalKey};
use crate::infra::reanalysis_requests::ANALYSIS_REQUESTED;

/// Reads and writes computed features over a borrowed connection.
pub struct FeatureRepository<'a> {
    conn: &'a Connection,
}

impl<'a> FeatureRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Store one track's computed features, replacing any existing row.
    ///
    /// The full record is written as JSON, with the scalars search filters on
    /// duplicated into their own columns. The JSON stays authoritative: the
    /// columns exist so SQLite can do the filtering, and are derived from the
    /// same record in one place here rather than by callers.
    pub fn upsert(
        &self,
        track_id: TrackId,
        features: &AudioFeatures,
        analyzer_version: i64,
    ) -> Result<()> {
        let json =
            serde_json::to_string(features).context("Failed to serialize computed features")?;
        // A tempo is only reported when the track actually has a pulse. A
        // candidate list that exists but failed the confidence threshold does
        // not become a filterable BPM, because a filter that matched it would
        // be matching against a number we do not believe.
        let primary_bpm = features
            .has_pulse()
            .then(|| features.primary_tempo())
            .flatten();
        let mode = features.mode.map(|m| match m {
            Mode::Major => "major",
            Mode::Minor => "minor",
        });

        self.conn.execute(
            "INSERT INTO audio_features (
                track_id, analyzer_version, analyzed_secs, features,
                primary_bpm, beat_confidence, tempo_stability, onset_rate,
                hpss_ratio, attack_sharpness, decay_time,
                lufs, crest_factor, dynamic_range,
                key_confidence, camelot, mode, modulation_count,
                spectral_centroid, spectral_rolloff, spectral_flatness,
                spectral_bandwidth, stereo_width, low_end_energy, timbre_jitter)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                     ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25)
             ON CONFLICT(track_id) DO UPDATE SET
                analyzer_version   = excluded.analyzer_version,
                analyzed_secs      = excluded.analyzed_secs,
                features           = excluded.features,
                primary_bpm        = excluded.primary_bpm,
                beat_confidence    = excluded.beat_confidence,
                tempo_stability    = excluded.tempo_stability,
                onset_rate         = excluded.onset_rate,
                hpss_ratio         = excluded.hpss_ratio,
                attack_sharpness   = excluded.attack_sharpness,
                decay_time         = excluded.decay_time,
                lufs               = excluded.lufs,
                crest_factor       = excluded.crest_factor,
                dynamic_range      = excluded.dynamic_range,
                key_confidence     = excluded.key_confidence,
                camelot            = excluded.camelot,
                mode               = excluded.mode,
                modulation_count   = excluded.modulation_count,
                spectral_centroid  = excluded.spectral_centroid,
                spectral_rolloff   = excluded.spectral_rolloff,
                spectral_flatness  = excluded.spectral_flatness,
                spectral_bandwidth = excluded.spectral_bandwidth,
                stereo_width       = excluded.stereo_width,
                low_end_energy     = excluded.low_end_energy,
                timbre_jitter      = excluded.timbre_jitter,
                created_at         = datetime('now')",
            params![
                track_id,
                analyzer_version,
                features.analyzed_secs,
                json,
                primary_bpm,
                features.beat_confidence,
                features.tempo_stability,
                features.onset_rate,
                features.hpss_ratio,
                features.attack_sharpness,
                features.decay_time,
                features.lufs,
                features.crest_factor,
                features.dynamic_range,
                features.key_confidence,
                features.camelot(),
                mode,
                features.modulation_count,
                features.spectral_centroid,
                features.spectral_rolloff,
                features.spectral_flatness,
                features.spectral_bandwidth,
                features.stereo_width,
                features.low_end_energy,
                features.timbre_jitter,
            ],
        )?;
        Ok(())
    }

    /// Read one track's computed features.
    pub fn get(&self, track_id: TrackId) -> Result<Option<AudioFeatures>> {
        let json: Option<String> = self
            .conn
            .query_row(
                "SELECT features FROM audio_features WHERE track_id = ?1",
                params![track_id],
                |row| row.get(0),
            )
            .optional()?;
        match json {
            Some(json) => Ok(Some(serde_json::from_str(&json).with_context(|| {
                format!("Stored features for track {track_id} could not be parsed")
            })?)),
            None => Ok(None),
        }
    }

    /// Each track's key, where the analysis was confident of it.
    pub fn sure_keys(&self) -> Result<HashMap<TrackId, MusicalKey>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, camelot FROM audio_features WHERE camelot IS NOT NULL")?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        rows.map(|row| {
            let (track_id, camelot): (TrackId, String) = row?;
            let key = MusicalKey::read(&camelot)
                .with_context(|| format!("Stored key {camelot:?} of track {track_id} is no key"))?;
            Ok((track_id, key))
        })
        .collect()
    }

    /// Read computed features for every track that has them.
    ///
    /// Rows at an older feature version are included: a stale feature is still
    /// a measurement, and callers that care about the version filter on it.
    pub fn all(&self) -> Result<Vec<(TrackId, i64, AudioFeatures)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, analyzer_version, features FROM audio_features")?;
        let mut rows = stmt.query([])?;
        let mut out = Vec::new();
        while let Some(row) = rows.next()? {
            let track_id: TrackId = row.get(0)?;
            let version: i64 = row.get(1)?;
            let json: String = row.get(2)?;
            let features = serde_json::from_str(&json).with_context(|| {
                format!("Stored features for track {track_id} could not be parsed")
            })?;
            out.push((track_id, version, features));
        }
        Ok(out)
    }

    /// Tracks needing feature work: no feature row, one at an older version, or
    /// one measured before the user asked to analyze every song again.
    ///
    /// The same shape as the embedding work queue, so the analysis pass is
    /// resumable and version-gated with no flag. Longest tracks first.
    pub fn tracks_needing_features(&self, feature_version: i64) -> Result<Vec<AudioSource>> {
        let sql = format!(
            "SELECT {AUDIO_SOURCE_COLUMNS}
             FROM tracks t
             LEFT JOIN audio_features f ON t.id = f.track_id
             WHERE {PRESENT_IN_HOME} AND (f.track_id IS NULL OR f.analyzer_version < ?1
                                          OR f.created_at < {ANALYSIS_REQUESTED})
             ORDER BY t.duration_secs DESC NULLS LAST"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![feature_version], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

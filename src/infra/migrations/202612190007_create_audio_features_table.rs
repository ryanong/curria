use anyhow::{Context, Result};
use rusqlite::Connection;

/// Computed features, keyed by track. A separate table from `tracks` because
/// these are derived values with a version and a recomputation story, whereas
/// `tracks` holds imported facts.
///
/// Every nullable column here means "undefined", never "zero". See
/// `crate::features::features` for why that distinction is load-bearing.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE IF NOT EXISTS audio_features (
                track_id           INTEGER PRIMARY KEY REFERENCES tracks(id) ON DELETE CASCADE,
                analyzer_version   INTEGER NOT NULL,
                analyzed_secs      REAL NOT NULL,
                features           TEXT NOT NULL,  -- JSON: the full AudioFeatures record
                -- Columns duplicated out of the JSON so search can filter on
                -- them in SQL. NULL where the feature is undefined, which is
                -- what excludes a track from a filter rather than matching it
                -- against a substituted value.
                primary_bpm        REAL,
                beat_confidence    REAL NOT NULL,
                tempo_stability    REAL,
                onset_rate         REAL NOT NULL,
                hpss_ratio         REAL NOT NULL,
                attack_sharpness   REAL NOT NULL,
                decay_time         REAL,
                lufs               REAL NOT NULL,
                crest_factor       REAL NOT NULL,
                dynamic_range      REAL NOT NULL,
                key_confidence     REAL NOT NULL,
                camelot            TEXT,
                mode               TEXT,
                modulation_count   INTEGER NOT NULL,
                spectral_centroid  REAL NOT NULL,
                spectral_rolloff   REAL NOT NULL,
                spectral_flatness  REAL NOT NULL,
                spectral_bandwidth REAL NOT NULL,
                stereo_width       REAL NOT NULL,
                low_end_energy     REAL NOT NULL,
                -- Mean frame-to-frame centroid change. Nullable only because a
                -- row written by an older analyzer predates the column; every
                -- row at the current version carries a measured value.
                timbre_jitter      REAL,
                created_at         TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE INDEX IF NOT EXISTS idx_audio_features_bpm
                ON audio_features(primary_bpm) WHERE primary_bpm IS NOT NULL;

            CREATE INDEX IF NOT EXISTS idx_audio_features_camelot
                ON audio_features(camelot) WHERE camelot IS NOT NULL;
            ",
    )
    .context("Failed to create computed feature tables")?;
    Ok(())
}

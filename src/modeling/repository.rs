//! Persistence for the modeling context's tables: `models` and
//! `label_readiness`. Scores live in [`crate::modeling::scores`].

use anyhow::{Context, Result};
use candle_core::Device;
use std::collections::HashMap;
use rusqlite::{Connection, OptionalExtension, params};

use crate::modeling::errors::ModelError;
use crate::modeling::featurization::FeatureStandardizer;
use crate::modeling::readiness::{LearningCurve, ReadinessVerdict};
use crate::modeling::trained_model::{ModelId, TrainedModel, ensure_compatible};

/// Reads and writes models and their readiness verdicts over a borrowed
/// connection.
pub struct ModelRepository<'a> {
    conn: &'a Connection,
}

impl<'a> ModelRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Save a trained model whole: weights, the standardization statistics
    /// they assume, calibrated thresholds, feature layout and analyzer version.
    ///
    /// The statistics travel with the weights because they are part of the
    /// model: applying the same weights under a transform fit on different
    /// data is a different classifier, and one nothing downstream could detect.
    pub fn save(&self, model: &TrainedModel) -> Result<ModelId> {
        let label_map = serde_json::to_string(&model.label_names)?;
        let feature_stats = serde_json::to_string(&model.standardizer)?;
        let thresholds = model
            .thresholds
            .as_ref()
            .map(serde_json::to_string)
            .transpose()?;
        self.conn.execute(
            "INSERT INTO models (label_map, weights, analyzer_version, feature_stats, thresholds, feature_layout)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                label_map,
                model.serialize_weights()?,
                model.analyzer_version,
                feature_stats,
                thresholds,
                model.feature_layout,
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// The id of the most recently trained model.
    pub fn latest_id(&self) -> Result<Option<ModelId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM models ORDER BY trained_at DESC, id DESC LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// The most recently trained model, loaded to predict on `device`.
    ///
    /// An incompatible model is refused before its weights are read, so it
    /// fails with what to do about it rather than with a weight-size mismatch.
    pub fn latest(&self, device: &Device) -> Result<Option<TrainedModel>, ModelError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, label_map, weights, analyzer_version, feature_stats, thresholds, feature_layout
                 FROM models ORDER BY trained_at DESC, id DESC LIMIT 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, ModelId>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Vec<u8>>(2)?,
                        row.get::<_, Option<i64>>(3)?,
                        row.get::<_, Option<String>>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<String>>(6)?,
                    ))
                },
            )
            .optional()?;

        let Some((id, label_map, weights, analyzer_version, stats, thresholds, layout)) = row else {
            return Ok(None);
        };
        ensure_compatible(analyzer_version, layout.as_deref())?;

        let label_names: Vec<String> =
            serde_json::from_str(&label_map).context("Stored label map could not be parsed")?;
        let stats = stats.context("The stored model has no feature statistics")?;
        let standardizer: FeatureStandardizer =
            serde_json::from_str(&stats).context("Stored feature statistics could not be parsed")?;
        let thresholds = thresholds
            .map(|json| serde_json::from_str(&json))
            .transpose()
            .context("Stored thresholds could not be parsed")?;
        Ok(Some(TrainedModel::from_stored(
            id,
            label_names,
            &weights,
            standardizer,
            thresholds,
            device,
        )?))
    }

    /// Persist per-label readiness verdicts and their learning-curve evidence
    /// for a model (task 6.1). Re-running for the same model overwrites the
    /// previous measurement, so a retrain leaves one current verdict per label.
    ///
    /// Several statements; run it inside a transaction.
    pub fn save_readiness(
        &self,
        model_id: ModelId,
        verdicts: &[ReadinessVerdict],
        curves: &[LearningCurve],
    ) -> Result<()> {
        let curve_by_label: HashMap<&str, &LearningCurve> =
            curves.iter().map(|c| (c.label.as_str(), c)).collect();

        let mut stmt = self.conn.prepare(
            "INSERT INTO label_readiness (model_id, label, ready, verdict, curve)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(model_id, label) DO UPDATE SET
                ready = excluded.ready,
                verdict = excluded.verdict,
                curve = excluded.curve,
                measured_at = datetime('now')",
        )?;
        for v in verdicts {
            let verdict_json = serde_json::to_string(v)
                .with_context(|| format!("Failed to serialize readiness verdict for {}", v.label))?;
            let curve_json = curve_by_label
                .get(v.label.as_str())
                .map(|c| serde_json::to_string(*c))
                .transpose()
                .with_context(|| format!("Failed to serialize learning curve for {}", v.label))?
                .unwrap_or_else(|| "null".to_string());
            stmt.execute(params![
                model_id,
                v.label,
                v.ready as i64,
                verdict_json,
                curve_json,
            ])?;
        }
        Ok(())
    }

    /// Record the label snapshot time a model's training set was read at.
    pub fn record_trained_as_of(&self, model_id: ModelId, at: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE models SET trained_as_of = ?2 WHERE id = ?1",
            params![model_id, at],
        )?;
        Ok(())
    }

    /// The label snapshot time a model was trained at. `None` for a model
    /// saved before snapshots were recorded.
    pub fn trained_as_of(&self, model_id: ModelId) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT trained_as_of FROM models WHERE id = ?1",
                params![model_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Load the readiness verdicts measured for a model, in label order.
    pub fn readiness(&self, model_id: ModelId) -> Result<Vec<ReadinessVerdict>> {
        let mut stmt = self.conn.prepare(
            "SELECT verdict FROM label_readiness WHERE model_id = ?1 ORDER BY label",
        )?;
        let rows = stmt.query_map(params![model_id], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            let json = row?;
            out.push(
                serde_json::from_str(&json)
                    .context("Stored readiness verdict could not be parsed")?,
            );
        }
        Ok(out)
    }
}

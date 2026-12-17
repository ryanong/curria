//! Persistence for `label_scores`: every score a model gave a (track, label)
//! pair, kept per model so a retrain never erases what an earlier model said.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::HashMap;

use crate::catalog::TrackId;
use crate::catalog::repository::PRESENT_IN_HOME;
use crate::modeling::trained_model::ModelId;

/// One model's score for one pair.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LabelScore {
    pub model_id: ModelId,
    /// The classifier's sigmoid output.
    pub score: f64,
    /// The model had not proved itself ready for the label when it scored it.
    pub provisional: bool,
}

pub struct ScoreRepository<'a> {
    conn: &'a Connection,
}

impl<'a> ScoreRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Record `model_id`'s score for a pair, replacing only that model's
    /// earlier score for it.
    pub fn record(
        &self,
        track_id: TrackId,
        label: &str,
        model_id: ModelId,
        score: f64,
        provisional: bool,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO label_scores (track_id, label, model_id, score, provisional)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(track_id, label, model_id) DO UPDATE SET
                score = excluded.score,
                provisional = excluded.provisional,
                scored_at = datetime('now')",
            params![track_id, label, model_id, score, provisional],
        )?;
        Ok(())
    }

    /// A track's score for each label under the latest model that scored it.
    pub fn latest_for(&self, track_id: TrackId) -> Result<HashMap<String, LabelScore>> {
        let mut stmt = self.conn.prepare(
            "SELECT s.label, s.model_id, s.score, s.provisional
             FROM label_scores s
             WHERE s.track_id = ?1
               AND s.model_id = (SELECT MAX(model_id) FROM label_scores
                                 WHERE track_id = s.track_id AND label = s.label)",
        )?;
        let rows = stmt.query_map(params![track_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                LabelScore {
                    model_id: row.get(1)?,
                    score: row.get(2)?,
                    provisional: row.get(3)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// `model_id`'s score for a pair, or `None` when it never scored it.
    pub fn score(
        &self,
        track_id: TrackId,
        label: &str,
        model_id: ModelId,
    ) -> Result<Option<LabelScore>> {
        Ok(self
            .conn
            .query_row(
                "SELECT score, provisional FROM label_scores
                 WHERE track_id = ?1 AND label = ?2 AND model_id = ?3",
                params![track_id, label, model_id],
                |row| {
                    Ok(LabelScore {
                        model_id,
                        score: row.get(0)?,
                        provisional: row.get(1)?,
                    })
                },
            )
            .optional()?)
    }

    /// Tracks `model_id` has not scored for any label.
    pub fn tracks_unscored_by(&self, model_id: ModelId) -> Result<Vec<TrackId>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT t.id FROM tracks t
                 WHERE {PRESENT_IN_HOME} AND t.id NOT IN (
                     SELECT track_id FROM label_scores WHERE model_id = ?1
                 )"
        ))?;
        let rows = stmt.query_map(params![model_id], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Tracks `model_id` has not scored for `label`.
    pub fn unscored_tracks(&self, model_id: ModelId, label: &str) -> Result<Vec<TrackId>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT t.id FROM tracks t
                 WHERE {PRESENT_IN_HOME} AND t.id NOT IN (
                     SELECT track_id FROM label_scores WHERE model_id = ?1 AND label = ?2
                 )
                 ORDER BY t.id"
        ))?;
        let rows = stmt.query_map(params![model_id, label], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

//! The user labels one track: adding the label when the track has no row for
//! it, rating the row it has otherwise.

use anyhow::{Result, anyhow};

use crate::catalog::{CatalogRepository, Fit, LabelRepository, TrackId};
use crate::infra::db::Db;

/// What labeling a track did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelOutcome {
    /// The track had no row for the label; one was added.
    Assigned { track_id: TrackId, fit: Fit },
    /// The track's existing row was rated.
    Rated { track_id: TrackId, fit: Fit },
}

pub struct LabelTrack<'a> {
    db: &'a Db,
}

impl<'a> LabelTrack<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Label the track at `path`, at `fit` or the assigned default of 5.
    pub fn run(&self, path: &str, label: &str, fit: Option<u8>) -> Result<LabelOutcome> {
        let fit = fit.map(Fit::new).transpose()?.unwrap_or(Fit::ASSIGNED);
        let catalog = CatalogRepository::new(self.db.conn());
        let track_id = catalog
            .track_id_at(path)?
            .ok_or_else(|| anyhow!("No track in the library at '{path}'"))?;
        self.label(track_id, label, fit)
    }

    /// Label a track the caller already knows.
    pub fn label(&self, track_id: TrackId, label: &str, fit: Fit) -> Result<LabelOutcome> {
        let labels = LabelRepository::new(self.db.conn());
        let has_row = labels.labels_for(track_id)?.iter().any(|l| l.name == label);
        if has_row {
            labels.rate(track_id, label, fit)?;
            Ok(LabelOutcome::Rated { track_id, fit })
        } else {
            labels.assign(track_id, label, fit)?;
            Ok(LabelOutcome::Assigned { track_id, fit })
        }
    }
}

//! Which tracks an analysis pass will process, and what each is missing.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashSet;

use crate::catalog::{AudioSource, CatalogRepository, TrackId};
use crate::features;
use crate::features::intensity::INTENSITY_VERSION;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;

/// Duration assumed for a track whose length is unknown, used only to weight
/// progress.
const ASSUMED_DURATION_SECS: f64 = 300.0;

/// A track and the measurements it is missing; at least one is.
#[derive(Debug, Clone)]
pub struct PlannedAnalysis {
    pub source: AudioSource,
    pub needs_features: bool,
    pub needs_intensity: bool,
}

impl PlannedAnalysis {
    /// The track's length, or the assumed one when it is unknown.
    pub(super) fn duration_secs(&self) -> f64 {
        self.source
            .duration_secs
            .filter(|d| d.is_finite() && *d > 0.0)
            .unwrap_or(ASSUMED_DURATION_SECS)
    }
}

/// The tracks an analysis pass will process, longest first.
#[derive(Debug, Clone)]
pub struct AnalyzePlan {
    pub tracks: Vec<PlannedAnalysis>,
}

impl AnalyzePlan {
    /// Plan the missing and out-of-date measurements, or every measurement of
    /// every track when `reprocess` is set. Needing no flag for the former is
    /// what makes an interrupted run resumable.
    pub(super) fn new(conn: &Connection, reprocess: bool) -> Result<Self> {
        let needs_features =
            ids(FeatureRepository::new(conn).tracks_needing_features(features::VERSION)?);
        let needs_intensity =
            ids(IntensityRepository::new(conn).tracks_needing_intensity(INTENSITY_VERSION)?);

        let mut tracks: Vec<PlannedAnalysis> = CatalogRepository::new(conn)
            .audio_sources()?
            .into_iter()
            .map(|source| PlannedAnalysis {
                needs_features: reprocess || needs_features.contains(&source.id),
                needs_intensity: reprocess || needs_intensity.contains(&source.id),
                source,
            })
            .filter(|track| track.needs_features || track.needs_intensity)
            .collect();
        tracks.sort_by(|a, b| b.duration_secs().total_cmp(&a.duration_secs()));
        Ok(Self { tracks })
    }

    /// Total audio to process, in seconds; the unit progress is reported in.
    /// The pass streams the whole file, so cost scales with duration.
    pub fn total_secs(&self) -> f64 {
        self.tracks.iter().map(PlannedAnalysis::duration_secs).sum()
    }

    /// How many of the tracks need an intensity curve.
    pub fn tracks_needing_intensity(&self) -> usize {
        self.tracks.iter().filter(|t| t.needs_intensity).count()
    }
}

fn ids(tracks: Vec<AudioSource>) -> HashSet<TrackId> {
    tracks.into_iter().map(|t| t.id).collect()
}

//! Which tracks an ingest will embed, and what it is about to cost: decided
//! before any work starts so a client can show it first.

use anyhow::Result;
use rusqlite::Connection;

use crate::catalog::{AudioSource, CatalogRepository};
use crate::embedding;
use crate::embedding::repository::EmbeddingRepository;
use crate::signal::chunk_count_for_duration;

/// Duration assumed for a track whose length is unknown, used only to weigh
/// progress and cost.
const ASSUMED_DURATION_SECS: f64 = 300.0;

/// The tracks an ingest will embed.
#[derive(Debug, Clone)]
pub struct IngestPlan {
    pub tracks: Vec<AudioSource>,
    /// Present when some tracks were embedded under an older analyzer.
    pub upgrade: Option<UpgradeCost>,
}

/// What a one-time analyzer upgrade is going to cost.
#[derive(Debug, Clone)]
pub struct UpgradeCost {
    /// Tracks embedded under an older analyzer version.
    pub stale_tracks: usize,
    pub audio_secs: f64,
    /// Windows the listening model has to hear.
    pub windows: usize,
}

impl IngestPlan {
    /// Plan the missing and out-of-date embeddings, or every embedding of
    /// every track when `reprocess` is set.
    pub(super) fn new(conn: &Connection, reprocess: bool) -> Result<Self> {
        let embeddings = EmbeddingRepository::new(conn);
        let tracks = if reprocess {
            CatalogRepository::new(conn).audio_sources()?
        } else {
            embeddings.tracks_needing_embeddings(embedding::VERSION)?
        };
        Ok(Self {
            upgrade: upgrade_cost(&embeddings.tracks_with_stale_embeddings(embedding::VERSION)?),
            tracks,
        })
    }

    /// Total audio to process, in seconds; the unit progress is reported in.
    pub fn total_secs(&self) -> f64 {
        self.tracks.iter().map(track_duration).sum()
    }
}

/// A track's length, or the assumed one when it is unknown.
pub(super) fn track_duration(track: &AudioSource) -> f64 {
    track
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(ASSUMED_DURATION_SECS)
}

fn upgrade_cost(stale: &[AudioSource]) -> Option<UpgradeCost> {
    (!stale.is_empty()).then(|| UpgradeCost {
        stale_tracks: stale.len(),
        audio_secs: stale.iter().map(track_duration).sum(),
        windows: stale.iter().map(window_count).sum(),
    })
}

fn window_count(track: &AudioSource) -> usize {
    chunk_count_for_duration(track_duration(track))
}

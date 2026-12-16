//! Which tracks an ingest will embed, and what it is about to cost: decided
//! before any work starts so a client can show it first.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashSet;

use crate::catalog::{AudioSource, CatalogRepository, TrackId};
use crate::embedding;
use crate::embedding::muq_repository::MuqRepository;
use crate::embedding::repository::EmbeddingRepository;
use crate::signal::chunk_count_for_duration;

/// Duration assumed for a track whose length is unknown, used only to weigh
/// progress and cost.
const ASSUMED_DURATION_SECS: f64 = 300.0;

/// A track and the embeddings it is missing; at least one is.
#[derive(Debug, Clone)]
pub struct PlannedTrack {
    pub source: AudioSource,
    pub needs_clap: bool,
    pub needs_muq: bool,
}

/// The tracks an ingest will embed.
#[derive(Debug, Clone)]
pub struct IngestPlan {
    pub tracks: Vec<PlannedTrack>,
    /// Present when some tracks were embedded under an older analyzer.
    pub upgrade: Option<UpgradeCost>,
    /// Present when some tracks have a current CLAP embedding and need only
    /// MuQ's.
    pub muq_top_up: Option<MuqTopUpCost>,
}

/// What a one-time analyzer upgrade is going to cost.
#[derive(Debug, Clone)]
pub struct UpgradeCost {
    /// Tracks embedded under an older analyzer version.
    pub stale_tracks: usize,
    pub audio_secs: f64,
    /// CLAP forward passes the recomputation needs.
    pub clap_passes: usize,
}

/// What adding MuQ embeddings to already-ingested tracks is going to cost.
#[derive(Debug, Clone)]
pub struct MuqTopUpCost {
    pub tracks: usize,
    pub audio_secs: f64,
    /// MuQ forward passes, one per window.
    pub muq_passes: usize,
}

impl IngestPlan {
    /// Plan the missing and out-of-date embeddings, or every embedding of
    /// every track when `reprocess` is set.
    pub(super) fn new(conn: &Connection, reprocess: bool) -> Result<Self> {
        let clap = EmbeddingRepository::new(conn);
        let needs_clap = ids(clap.tracks_needing_embeddings(embedding::VERSION)?);
        let needs_muq =
            ids(MuqRepository::new(conn).tracks_needing_embeddings(embedding::MUQ_VERSION)?);

        let tracks: Vec<PlannedTrack> = CatalogRepository::new(conn)
            .audio_sources()?
            .into_iter()
            .map(|source| PlannedTrack {
                needs_clap: reprocess || needs_clap.contains(&source.id),
                needs_muq: reprocess || needs_muq.contains(&source.id),
                source,
            })
            .filter(|track| track.needs_clap || track.needs_muq)
            .collect();

        Ok(Self {
            upgrade: upgrade_cost(&clap.tracks_with_stale_embeddings(embedding::VERSION)?),
            muq_top_up: muq_top_up_cost(&tracks),
            tracks,
        })
    }

    /// Total audio to process, in seconds; the unit progress is reported in.
    pub fn total_secs(&self) -> f64 {
        self.tracks.iter().map(|t| track_duration(&t.source)).sum()
    }

    pub fn needs_clap(&self) -> bool {
        self.tracks.iter().any(|t| t.needs_clap)
    }

    pub fn needs_muq(&self) -> bool {
        self.tracks.iter().any(|t| t.needs_muq)
    }
}

/// A track's length, or the assumed one when it is unknown.
pub(super) fn track_duration(track: &AudioSource) -> f64 {
    track
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(ASSUMED_DURATION_SECS)
}

fn ids(tracks: Vec<AudioSource>) -> HashSet<TrackId> {
    tracks.into_iter().map(|t| t.id).collect()
}

fn upgrade_cost(stale: &[AudioSource]) -> Option<UpgradeCost> {
    (!stale.is_empty()).then(|| UpgradeCost {
        stale_tracks: stale.len(),
        audio_secs: stale.iter().map(track_duration).sum(),
        clap_passes: stale.iter().map(window_count).sum(),
    })
}

fn muq_top_up_cost(planned: &[PlannedTrack]) -> Option<MuqTopUpCost> {
    let top_ups: Vec<&AudioSource> = planned
        .iter()
        .filter(|t| t.needs_muq && !t.needs_clap)
        .map(|t| &t.source)
        .collect();
    (!top_ups.is_empty()).then(|| MuqTopUpCost {
        tracks: top_ups.len(),
        audio_secs: top_ups.iter().map(|t| track_duration(t)).sum(),
        muq_passes: top_ups.iter().map(|t| window_count(t)).sum(),
    })
}

fn window_count(track: &AudioSource) -> usize {
    chunk_count_for_duration(track_duration(track))
}

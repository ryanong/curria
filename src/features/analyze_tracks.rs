//! Compute and store audio features for every track that needs them.
//!
//! Structured like ingest: workers own no database handle and hand their
//! results to a single writer on the calling thread, so there is only one
//! concurrency pattern in the codebase to reason about. The work differs — one
//! streamed decode and an STFT per track rather than CLAP inference.

use anyhow::Result;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use crate::catalog::{AudioSource, CatalogRepository, TrackId};
use crate::features;
use crate::features::repository::FeatureRepository;
use crate::features::{AudioFeatures, analyze_file};
use crate::infra::db::Db;
use crate::infra::progress::Progress;

/// Duration assumed for a track whose length is unknown, used only to weight
/// progress.
const ASSUMED_DURATION_SECS: f64 = 300.0;

/// Default worker count: one per core.
///
/// Unlike ingest there is no ONNX session to hold a gigabyte of weights, so
/// the only per-worker cost is the frame series of the track in flight.
pub fn default_analyze_jobs() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

/// The tracks an analysis pass will process.
#[derive(Debug, Clone)]
pub struct AnalyzePlan {
    pub tracks: Vec<AudioSource>,
}

impl AnalyzePlan {
    /// Total audio to process, in seconds; the unit progress is reported in.
    /// The pass streams the whole file, so cost scales with duration.
    pub fn total_secs(&self) -> f64 {
        self.tracks.iter().map(track_duration).sum()
    }
}

/// What an analysis pass did.
#[derive(Debug, Clone, Default)]
pub struct AnalyzeReport {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    /// Whether the run stopped early at the caller's request.
    pub cancelled: bool,
}

pub struct AnalyzeTracks<'a> {
    db: &'a Db,
}

impl<'a> AnalyzeTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Decide which tracks to analyse.
    ///
    /// A track needs work when it has no feature row, or one computed under an
    /// older [`features::VERSION`]. Both cases are handled without a flag,
    /// which is what makes an interrupted run resumable. `reprocess` takes
    /// every track regardless of version.
    pub fn plan(&self, reprocess: bool) -> Result<AnalyzePlan> {
        let tracks = if reprocess {
            CatalogRepository::new(self.db.conn()).audio_sources()?
        } else {
            FeatureRepository::new(self.db.conn()).tracks_needing_features(features::VERSION)?
        };
        Ok(AnalyzePlan { tracks })
    }

    /// Analyse every planned track with `jobs` workers. Workers check for
    /// cancellation before taking each track.
    pub fn run(
        &self,
        plan: &AnalyzePlan,
        jobs: usize,
        progress: &dyn Progress,
    ) -> Result<AnalyzeReport> {
        let tracks = &plan.tracks;
        let jobs = jobs.max(1);
        progress.start(plan.total_secs().round().max(1.0) as u64);

        let next = AtomicUsize::new(0);
        let (tx, rx) = sync_channel::<Job>(jobs.saturating_mul(2));
        let mut report = AnalyzeReport {
            total: tracks.len(),
            ..AnalyzeReport::default()
        };
        let repository = FeatureRepository::new(self.db.conn());

        let write_result = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..jobs)
                .map(|_| {
                    let tx = tx.clone();
                    let next = &next;
                    scope.spawn(move || worker(tracks, next, tx, progress))
                })
                .collect();
            drop(tx);

            let result = (|| -> Result<()> {
                for job in rx {
                    apply(&repository, &mut report, job.outcome, progress)?;
                    progress.advance(job.weight);
                }
                Ok(())
            })();

            for handle in handles {
                let _ = handle.join();
            }
            result
        });

        write_result?;
        report.cancelled = progress.is_cancelled();
        Ok(report)
    }
}

/// The outcome of analysing one track, before any database write.
enum TrackOutcome {
    Success {
        track_id: TrackId,
        features: Box<AudioFeatures>,
        warnings: Vec<String>,
    },
    /// The file is absent from disk; the track is skipped.
    Missing { path: String },
    /// Analysis failed; the run continues and reports it.
    Failed(String),
}

/// A completed track's outcome plus its progress weight.
struct Job {
    weight: u64,
    outcome: TrackOutcome,
}

fn worker(
    tracks: &[AudioSource],
    next: &AtomicUsize,
    tx: SyncSender<Job>,
    progress: &dyn Progress,
) {
    while !progress.is_cancelled() {
        let index = next.fetch_add(1, Ordering::SeqCst);
        let Some(track) = tracks.get(index) else {
            break;
        };
        let job = Job {
            weight: track_duration(track).round() as u64,
            outcome: process_track(track),
        };
        if tx.send(job).is_err() {
            break; // the writer is gone
        }
    }
}

/// Persist one outcome. The only place the analysis pass writes. A feature
/// row is a single statement, so each track commits atomically on its own.
fn apply(
    repository: &FeatureRepository,
    report: &mut AnalyzeReport,
    outcome: TrackOutcome,
    progress: &dyn Progress,
) -> Result<()> {
    match outcome {
        TrackOutcome::Success {
            track_id,
            features,
            warnings,
        } => {
            for warning in &warnings {
                progress.warn(warning);
            }
            repository.upsert(track_id, &features, features::VERSION)?;
            report.succeeded += 1;
        }
        TrackOutcome::Missing { path } => {
            progress.warn(&format!("File not found, skipping: {path}"));
            report.failed += 1;
        }
        TrackOutcome::Failed(message) => {
            progress.error(&message);
            report.failed += 1;
        }
    }
    Ok(())
}

fn track_duration(track: &AudioSource) -> f64 {
    track
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(ASSUMED_DURATION_SECS)
}

/// Analyse one track. No database access, and no failure escapes: one bad
/// file is reported and the run continues.
fn process_track(track: &AudioSource) -> TrackOutcome {
    let path = Path::new(&track.path);
    if !path.exists() {
        return TrackOutcome::Missing {
            path: track.path.clone(),
        };
    }
    match analyze_file(path) {
        Ok((features, warnings)) => TrackOutcome::Success {
            track_id: track.id,
            features: Box::new(features),
            warnings,
        },
        Err(e) => TrackOutcome::Failed(format!("{}: {e:#}", track.path)),
    }
}

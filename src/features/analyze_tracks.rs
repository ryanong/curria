//! Compute and store audio features for every track that needs them.
//!
//! Structured like ingest: workers own no database handle and hand their
//! results to a single writer on the calling thread, so there is only one
//! concurrency pattern in the codebase to reason about. The work differs — one
//! streamed decode and an STFT per track rather than model inference.

use anyhow::Result;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use crate::catalog::TrackId;
use crate::catalog::unreadable_song::UnreadableSong;
use crate::features;
use crate::features::analyze_plan::{AnalyzePlan, PlannedAnalysis};
use crate::features::fingerprint::Fingerprint;
use crate::features::fingerprint_repository::FingerprintRepository;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;
use crate::features::{AudioFeatures, INTENSITY_VERSION, MeasuredIntensity, analyze_file};
use crate::infra::db::Db;
use crate::infra::progress::Progress;

/// Default worker count: one per core.
///
/// Unlike ingest there is no ONNX session to hold a gigabyte of weights, so
/// the only per-worker cost is the frame series of the track in flight.
pub fn default_analyze_jobs() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

/// What an analysis pass did.
#[derive(Debug, Clone, Default)]
pub struct AnalyzeReport {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    /// Whether the run stopped early at the caller's request.
    pub cancelled: bool,
    /// Songs whose file was there but could not be read.
    pub unreadable: Vec<UnreadableSong>,
}

pub struct AnalyzeTracks<'a> {
    db: &'a Db,
}

impl<'a> AnalyzeTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Decide which tracks to analyse: those whose features or intensity are
    /// missing or old, or all of them when `reprocess` is set.
    pub fn plan(&self, reprocess: bool) -> Result<AnalyzePlan> {
        AnalyzePlan::new(self.db.conn(), reprocess)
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
                    self.apply(&mut report, job.outcome, progress)?;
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

    /// Persist one outcome. The only place the analysis pass writes. Each
    /// measurement is a single statement under its own version, so an
    /// interruption between the two leaves only the second to be redone.
    fn apply(
        &self,
        report: &mut AnalyzeReport,
        outcome: TrackOutcome,
        progress: &dyn Progress,
    ) -> Result<()> {
        match outcome {
            TrackOutcome::Success {
                track_id,
                features,
                intensity,
                warnings,
            } => {
                for warning in &warnings {
                    progress.warn(warning);
                }
                if let Some((features, fingerprint)) = features {
                    FeatureRepository::new(self.db.conn()).upsert(
                        track_id,
                        &features,
                        features::VERSION,
                    )?;
                    FingerprintRepository::new(self.db.conn()).write(
                        track_id,
                        &fingerprint,
                        features::VERSION,
                    )?;
                }
                if let Some(intensity) = intensity {
                    IntensityRepository::new(self.db.conn()).write(
                        track_id,
                        &intensity,
                        INTENSITY_VERSION,
                    )?;
                }
                report.succeeded += 1;
            }
            TrackOutcome::Missing { path } => {
                progress.warn(&format!("File not found, skipping: {path}"));
                report.failed += 1;
            }
            TrackOutcome::Failed { path, reason } => {
                progress.error(&format!("{path}: {reason}"));
                report
                    .unreadable
                    .push(UnreadableSong::damaged(&path, reason));
                report.failed += 1;
            }
        }
        Ok(())
    }
}

/// The outcome of analysing one track, before any database write. Holds only
/// the measurements the track needed, so current rows are left alone.
enum TrackOutcome {
    Success {
        track_id: TrackId,
        /// The fingerprint comes with the features, under the same version.
        features: Option<(Box<AudioFeatures>, Fingerprint)>,
        intensity: Option<Box<MeasuredIntensity>>,
        warnings: Vec<String>,
    },
    /// The file is absent from disk; the track is skipped.
    Missing { path: String },
    /// Analysis failed; the run continues and reports it.
    Failed { path: String, reason: String },
}

/// A completed track's outcome plus its progress weight.
struct Job {
    weight: u64,
    outcome: TrackOutcome,
}

fn worker(
    tracks: &[PlannedAnalysis],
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
            weight: track.duration_secs().round() as u64,
            outcome: process_track(track),
        };
        if tx.send(job).is_err() {
            break; // the writer is gone
        }
    }
}

/// Analyse one track. No database access, and no failure escapes: one bad
/// file is reported and the run continues.
fn process_track(track: &PlannedAnalysis) -> TrackOutcome {
    let source = &track.source;
    let path = Path::new(&source.path);
    if !path.exists() {
        return TrackOutcome::Missing {
            path: source.path.clone(),
        };
    }
    match analyze_file(path) {
        Ok(analysis) => TrackOutcome::Success {
            track_id: source.id,
            features: track
                .needs_features
                .then(|| (Box::new(analysis.features), analysis.fingerprint)),
            intensity: track.needs_intensity.then(|| Box::new(analysis.intensity)),
            warnings: analysis.warnings,
        },
        Err(e) => TrackOutcome::Failed {
            path: source.path.clone(),
            reason: format!("{e:#}"),
        },
    }
}

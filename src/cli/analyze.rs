//! `curria analyze`: compute and store features for every track that needs them.
//!
//! Structured like `ingest`: workers own no database handle and hand their
//! results to a single writer on this thread, so the `Store` is never shared
//! across threads. The work each worker does is different — one streamed
//! decode and an STFT rather than CLAP inference — but the ownership story is
//! the same one, deliberately, so there is only one concurrency pattern in the
//! codebase to reason about.

use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::sync_channel;

use crate::features::{AudioFeatures, analyze_file};
use crate::features;
use crate::store::{Store, TrackRecord};

/// Duration assumed for a track whose length is unknown, used only to weight
/// the progress bar.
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

/// The outcome of analysing one track, before any database write.
enum TrackOutcome {
    Success {
        track_id: i64,
        features: Box<AudioFeatures>,
    },
    /// The file is absent from disk; the track is skipped.
    Missing { path: String },
    /// Analysis failed; the run continues and reports it.
    Failed(String),
}

/// A completed track's outcome plus its progress-bar weight.
struct Job {
    weight: u64,
    outcome: TrackOutcome,
}

/// Run the analysis pass over every track that needs one.
///
/// A track needs work when it has no feature row, or when its row was computed
/// under an older [`features::VERSION`]. Both cases are handled without a flag,
/// which is what makes an interrupted run resumable: re-running picks up
/// exactly the tracks that did not commit. `--reprocess` forces every track
/// regardless of version.
pub fn run(store: &Store, reprocess: bool, jobs: usize) -> Result<()> {
    let tracks = if reprocess {
        eprintln!("Recomputing features for all tracks...");
        store.get_all_tracks(None)?
    } else {
        store.get_tracks_needing_features(features::VERSION)?
    };

    if tracks.is_empty() {
        println!(
            "All tracks already have computed features at version {feature_version}. Nothing to do.",
            feature_version = features::VERSION
        );
        return Ok(());
    }

    let total_secs: f64 = tracks.iter().map(track_duration).sum();
    eprintln!(
        "Analysing {} track(s), {:.1} hours of audio...",
        tracks.len(),
        total_secs / 3600.0
    );

    let pb = ProgressBar::new(total_secs.round().max(1.0) as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            // Cost scales with a track's duration — the pass streams the whole
            // file — so progress and ETA are weighted by audio seconds rather
            // than by track count.
            .template("{msg}\n{wide_bar} {percent}% of audio [{eta_precise} remaining]")?
            .progress_chars("=> "),
    );

    let tracks = Arc::new(tracks);
    let next = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = sync_channel::<Job>(jobs.saturating_mul(2).max(1));

    let mut handles = Vec::with_capacity(jobs);
    for _ in 0..jobs.max(1) {
        let tracks = Arc::clone(&tracks);
        let next = Arc::clone(&next);
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || worker(&tracks, &next, tx)));
    }
    drop(tx);

    let mut summary = Summary::default();
    let write_result: Result<()> = (|| {
        for job in rx {
            pb.set_message(format!(
                "{}/{} tracks",
                summary.success + summary.errors,
                tracks.len()
            ));
            apply(store, &pb, &mut summary, job.weight, job.outcome)?;
        }
        Ok(())
    })();

    for handle in handles {
        let _ = handle.join();
    }

    write_result?;
    pb.finish_with_message("Analysis complete");
    println!(
        "\nAnalysis summary: {} succeeded, {} failed, {} total (feature version {feature_version})",
        summary.success,
        summary.errors,
        tracks.len(),
        feature_version = features::VERSION
    );
    Ok(())
}

fn worker(tracks: &[TrackRecord], next: &AtomicUsize, tx: std::sync::mpsc::SyncSender<Job>) {
    loop {
        let index = next.fetch_add(1, Ordering::SeqCst);
        if index >= tracks.len() {
            break;
        }
        let track = &tracks[index];
        let weight = track_duration(track).round() as u64;
        if tx
            .send(Job {
                weight,
                outcome: process_track(track),
            })
            .is_err()
        {
            break; // the writer is gone
        }
    }
}

#[derive(Default)]
struct Summary {
    success: usize,
    errors: usize,
}

/// Persist one outcome. The only place this command writes the `Store`.
fn apply(
    store: &Store,
    pb: &ProgressBar,
    summary: &mut Summary,
    weight: u64,
    outcome: TrackOutcome,
) -> Result<()> {
    match outcome {
        TrackOutcome::Success { track_id, features } => {
            store.upsert_audio_features(track_id, &features, features::VERSION)?;
            summary.success += 1;
        }
        TrackOutcome::Missing { path } => {
            pb.println(format!("Warning: File not found, skipping: {path}"));
            summary.errors += 1;
        }
        TrackOutcome::Failed(message) => {
            pb.println(format!("Error: {message}"));
            summary.errors += 1;
        }
    }
    pb.inc(weight);
    Ok(())
}

fn track_duration(track: &TrackRecord) -> f64 {
    track
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(ASSUMED_DURATION_SECS)
}

/// Analyse one track. No database access, and no failure escapes: one bad file
/// is reported and the run continues.
fn process_track(track: &TrackRecord) -> TrackOutcome {
    let path = Path::new(&track.path);
    if !path.exists() {
        return TrackOutcome::Missing {
            path: track.path.clone(),
        };
    }
    match analyze_file(path) {
        Ok(features) => TrackOutcome::Success {
            track_id: track.id,
            features: Box::new(features),
        },
        Err(e) => TrackOutcome::Failed(format!("{}: {e:#}", track.path)),
    }
}

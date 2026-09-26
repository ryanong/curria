use anyhow::Result;
use candle_core::Device;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::Arc;

use crate::embedding;
use crate::signal::{chunk_count_for_duration, extract_chunks_from_file};
use crate::catalog::dedup::compute_file_hash;
use crate::embedding::encoder::{ClapAudioEncoder, homogeneity, mean_embedding};
use crate::store::{ChunkEmbedding, Store, TrackRecord};

/// Duration assumed for a track whose length is unknown, used only to weight
/// the progress bar.
const ASSUMED_DURATION_SECS: f64 = 300.0;

/// The outcome of embedding one track, before any database write.
///
/// Per-track computation is deliberately a pure function of `(track, encoder)`:
/// it reads the file, derives chunk audio, and runs inference, but never
/// touches the `Store`. Workers own only their encoder and the read-only track
/// list, so the only value that crosses back to the writer is one of these —
/// the database stays owned by a single thread.
enum TrackOutcome {
    /// Everything needed to persist the track was computed.
    Success {
        track_id: i64,
        file_hash: String,
        chunk_rows: Vec<ChunkEmbedding>,
        mean: Vec<f32>,
        homogeneity: Option<f32>,
        /// Diagnostic warnings collected while processing (emitted, not
        /// stored, by the writer so they never interleave with a progress bar).
        warnings: Vec<String>,
    },
    /// The file is absent from disk; the track is skipped.
    Missing { path: String },
    /// Processing failed; the run continues and reports it.
    Failed(String),
}

/// A completed track's outcome plus its progress-bar weight, sent to the writer.
struct Job {
    weight: u64,
    outcome: TrackOutcome,
}

/// Run the ingest command: compute embeddings for all tracks that need them.
///
/// A track needs work when it has no stored embedding, or when its stored
/// embedding was computed under an older [`embedding::VERSION`]. Version
/// mismatches are recomputed without requiring a flag; `--reprocess` forces
/// every track regardless of version.
///
/// `jobs` workers each own a [`ClapAudioEncoder`] and draw tracks from a shared
/// cursor; a single writer on this thread owns the [`Store`] and performs every
/// database write. `jobs == 1` keeps the same single code path, so there is no
/// divergent serial implementation to drift from it.
pub fn run(store: &Store, device: &Device, reprocess: bool, jobs: usize) -> Result<()> {
    let tracks = if reprocess {
        eprintln!("Reprocessing all tracks...");
        store.get_all_tracks(None)?
    } else {
        store.get_tracks_needing_embeddings(embedding::VERSION)?
    };

    if tracks.is_empty() {
        println!(
            "All tracks already have embeddings at analyzer version {}. Nothing to do.",
            embedding::VERSION
        );
        return Ok(());
    }

    let stale = store.get_tracks_with_stale_embeddings(embedding::VERSION)?;
    if !stale.is_empty() {
        report_recomputation_cost(&stale);
    }

    eprintln!("Processing {} tracks...", tracks.len());

    let total_secs: f64 = tracks.iter().map(track_duration).sum();
    let pb = ProgressBar::new(total_secs.round().max(1.0) as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            // Cost per track scales with its duration, so progress and ETA are
            // weighted by audio seconds rather than track count.
            .template("{msg}\n{wide_bar} {percent}% of audio [{eta_precise} remaining]")?
            .progress_chars("=> "),
    );

    // One owned session per worker (D1): each encoder is created here and
    // moved into its worker thread, so no session is ever aliased.
    let mut encoders = Vec::with_capacity(jobs);
    for _ in 0..jobs {
        encoders.push(ClapAudioEncoder::new(device)?);
    }

    let tracks = Arc::new(tracks);
    let next = Arc::new(AtomicUsize::new(0));
    // Bounded so a burst of fast tracks cannot queue unboundedly many results
    // ahead of the writer (D5); the heavy state (sessions) is already bounded
    // by `jobs`.
    let (tx, rx) = sync_channel::<Job>(jobs.saturating_mul(2).max(1));

    let mut handles = Vec::with_capacity(jobs);
    for encoder in encoders {
        let tracks = Arc::clone(&tracks);
        let next = Arc::clone(&next);
        let tx = tx.clone();
        handles.push(std::thread::spawn(move || {
            worker(&tracks, &next, tx, encoder);
        }));
    }
    // Drop the writer's own sender so the channel closes once every worker
    // finishes and drops its clone.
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

    // Join workers whether or not the writer errored: a writer error drops
    // `rx`, which closes the channel and lets every worker's next send fail and
    // exit rather than block forever.
    for handle in handles {
        let _ = handle.join();
    }

    write_result?;
    finish(&pb, &summary, tracks.len());
    Ok(())
}

/// A worker: pull track indices from the shared cursor until exhausted and send
/// each outcome to the writer. It owns the encoder outright, so inference is
/// never entered by more than one thread at a time.
fn worker(
    tracks: &[TrackRecord],
    next: &AtomicUsize,
    tx: std::sync::mpsc::SyncSender<Job>,
    mut encoder: ClapAudioEncoder,
) {
    loop {
        let index = next.fetch_add(1, Ordering::SeqCst);
        if index >= tracks.len() {
            break;
        }
        let track = &tracks[index];
        let weight = track_duration(track).round() as u64;
        let outcome = process_track(&mut encoder, track);
        if tx.send(Job { weight, outcome }).is_err() {
            break; // the writer is gone; stop pulling work
        }
    }
}

/// Aggregate success/error counts and chunk totals across the run.
#[derive(Default)]
struct Summary {
    success: usize,
    errors: usize,
    chunks_written: usize,
}

/// Emit any warnings from an outcome atomically above the progress bar.
fn emit_warnings(pb: &ProgressBar, warnings: &[String]) {
    for warning in warnings {
        pb.println(format!("Warning: {warning}"));
    }
}

/// Persist a successful outcome and fold its bookkeeping into the summary.
///
/// This is the *only* place the `Store` is written, and it runs on the single
/// writer thread.
fn apply(
    store: &Store,
    pb: &ProgressBar,
    summary: &mut Summary,
    weight: u64,
    outcome: TrackOutcome,
) -> Result<()> {
    match outcome {
        TrackOutcome::Success {
            track_id,
            file_hash,
            chunk_rows,
            mean,
            homogeneity,
            warnings,
        } => {
            emit_warnings(pb, &warnings);
            let chunk_count = chunk_rows.len();
            store.write_track_embedding(
                track_id,
                &file_hash,
                &chunk_rows,
                &mean,
                homogeneity,
                chunk_count,
                embedding::VERSION,
            )?;
            summary.success += 1;
            summary.chunks_written += chunk_count;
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

fn finish(pb: &ProgressBar, summary: &Summary, total: usize) {
    pb.finish_with_message("Ingestion complete");
    println!(
        "\nIngestion summary: {} succeeded, {} failed, {} total, {} chunk embeddings written (analyzer version {})",
        summary.success, summary.errors, total, summary.chunks_written, embedding::VERSION
    );
}

fn track_duration(track: &TrackRecord) -> f64 {
    track
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(ASSUMED_DURATION_SECS)
}

/// Tell the user what a one-time analyzer upgrade is going to cost, and to
/// back up the database, before any work begins.
fn report_recomputation_cost(stale: &[TrackRecord]) {
    let audio_secs: f64 = stale.iter().map(track_duration).sum();
    let passes: usize = stale
        .iter()
        .map(|t| chunk_count_for_duration(track_duration(t)))
        .sum();

    eprintln!(
        "\nAnalyzer version upgrade detected (now version {analyzer_version}).\n  \
         {} track(s) were embedded under an older analyzer and will be recomputed.\n  \
         One-time cost: {:.1} hours of audio, {} CLAP passes.\n  \
         This run is resumable — an interruption loses only the track in flight.\n  \
         Recommended: back up your database before continuing. There is no \
         forward-compatible path for the new schema on older builds, so rollback \
         means restoring that copy.\n",
        stale.len(),
        audio_secs / 3600.0,
        passes,
        analyzer_version = embedding::VERSION
    );
}

/// Embed one track: hash, decode, chunk, encode. No database access.
///
/// Returns a [`TrackOutcome`] describing what the caller should persist. Any
/// failure is captured into the outcome rather than propagated, so one bad
/// track cannot abort the run or disturb any in-flight sibling.
fn process_track(encoder: &mut ClapAudioEncoder, track: &TrackRecord) -> TrackOutcome {
    let path = Path::new(&track.path);
    if !path.exists() {
        return TrackOutcome::Missing {
            path: track.path.clone(),
        };
    }

    let mut warnings = Vec::new();

    let file_hash = match compute_file_hash(path) {
        Ok(hash) => hash,
        Err(e) => return TrackOutcome::Failed(format!("{e:#}")),
    };

    // Decode only the spans that get embedded: clamp(floor(duration / 45), 4,
    // 16) chunks across the 5%-95% span, placed from the container's duration.
    let (chunks, duration_secs) = match extract_chunks_from_file(path) {
        Ok(chunks) => chunks,
        Err(e) => return TrackOutcome::Failed(format!("{e:#}")),
    };
    if chunks.is_empty() {
        return TrackOutcome::Failed("Could not extract any audio chunks".to_string());
    }

    let expected = chunk_count_for_duration(duration_secs);
    if chunks.len() < expected {
        warnings.push(format!(
            "{} chunks extracted where {} were expected — the 5%-95% span of this \
             {:.0}s track cannot hold more without overlap: {}",
            chunks.len(),
            expected,
            duration_secs,
            path.display()
        ));
    }

    // One embedding per chunk. Borrowed, not cloned: a chunk is 1.9 MB.
    let waveforms: Vec<&[f32]> = chunks.iter().map(|c| c.samples.as_slice()).collect();
    let embeddings = match encoder.encode_chunks_individually(&waveforms) {
        Ok(embeddings) => embeddings,
        Err(e) => return TrackOutcome::Failed(format!("{e:#}")),
    };

    let chunk_rows: Vec<ChunkEmbedding> = chunks
        .iter()
        .zip(embeddings.iter())
        .enumerate()
        .map(|(index, (chunk, embedding))| ChunkEmbedding {
            chunk_index: index,
            offset_secs: chunk.offset_secs,
            embedding: embedding.clone(),
        })
        .collect();

    TrackOutcome::Success {
        track_id: track.id,
        file_hash,
        chunk_rows,
        mean: mean_embedding(&embeddings),
        homogeneity: homogeneity(&embeddings),
        warnings,
    }
}

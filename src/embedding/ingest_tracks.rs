//! Compute and store the embeddings every track is missing.
//!
//! Workers own no database handle: each draws tracks from a shared cursor,
//! decodes them, takes its turn with the one encoder, and hands its result to a
//! single writer on the calling thread. The writer commits one track per
//! transaction, so an interrupted or cancelled run never leaves a track
//! half-written, and re-running picks up exactly the tracks that did not
//! commit.

use anyhow::{Result, anyhow, ensure};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use crate::catalog::file_hash::compute_file_hash;
use crate::catalog::unreadable_song::UnreadableSong;
use crate::catalog::{AudioSource, CatalogRepository, TrackId};
use crate::embedding;
use crate::embedding::audio_encoder::{Accelerator, AudioEncoder};
use crate::embedding::ingest_plan::{IngestPlan, track_duration};
use crate::embedding::model_files;
use crate::embedding::repository::{ChunkEmbedding, EmbeddingRepository, TrackEmbedding};
use crate::infra::db::Db;
use crate::infra::progress::Progress;
use crate::signal::{
    AudioChunk, ExtractedChunks, chunk_count_for_duration, extract_chunks_from_file,
};

/// What an ingest run did.
#[derive(Debug, Clone, Default)]
pub struct IngestReport {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    /// Windows whose embeddings were stored.
    pub chunks_written: usize,
    /// Whether the run stopped early at the caller's request.
    pub cancelled: bool,
    /// Songs whose file was there but could not be read.
    pub unreadable: Vec<UnreadableSong>,
}

pub struct IngestTracks<'a> {
    db: &'a Db,
    model: Option<PathBuf>,
}

impl<'a> IngestTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db, model: None }
    }

    /// Read the listening model from the folder `path` instead of its default
    /// location.
    pub fn with_model(self, path: PathBuf) -> Self {
        Self {
            model: Some(path),
            ..self
        }
    }

    /// Decide which tracks need embeddings: those without any, or with some of
    /// an older version. `reprocess` takes every track.
    pub fn plan(&self, reprocess: bool) -> Result<IngestPlan> {
        IngestPlan::new(self.db.conn(), reprocess)
    }

    /// Embed every planned track with `jobs` workers.
    ///
    /// Progress is weighted by audio seconds. Workers check for cancellation
    /// before taking each track; tracks already in flight still complete and
    /// are written. Fails before the first track when the listening model's
    /// files are missing.
    pub fn run(
        &self,
        plan: &IngestPlan,
        jobs: usize,
        progress: &dyn Progress,
    ) -> Result<IngestReport> {
        let tracks = &plan.tracks;
        let jobs = jobs.max(1);
        progress.start(plan.total_secs().round().max(1.0) as u64);

        let encoder = Mutex::new(self.load_encoder(progress)?);

        let next = AtomicUsize::new(0);
        // Bounded so a burst of fast tracks cannot queue unboundedly many
        // results ahead of the writer.
        let (tx, rx) = sync_channel::<Job>(jobs.saturating_mul(2));
        let mut report = IngestReport {
            total: tracks.len(),
            ..IngestReport::default()
        };

        let write_result = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..jobs)
                .map(|_| {
                    let tx = tx.clone();
                    let (next, encoder) = (&next, &encoder);
                    scope.spawn(move || worker(tracks, next, tx, encoder, progress))
                })
                .collect();
            // Drop the writer's own sender so the channel closes once every
            // worker finishes.
            drop(tx);

            let result = (|| -> Result<()> {
                for job in rx {
                    self.apply(&mut report, job.outcome, progress)?;
                    progress.advance(job.weight);
                }
                Ok(())
            })();

            // A writer error drops the receiver, so every worker's next send
            // fails and it exits rather than blocking forever.
            for handle in handles {
                let _ = handle.join();
            }
            result
        });

        write_result?;
        report.cancelled = progress.is_cancelled();
        Ok(report)
    }

    fn load_encoder(&self, progress: &dyn Progress) -> Result<AudioEncoder> {
        let path = match &self.model {
            Some(path) => path.clone(),
            None => model_files::audio_model_dir()?,
        };
        let encoder = AudioEncoder::load(&path, Accelerator::platform_default())?;
        for note in encoder.notes() {
            progress.note(note);
        }
        Ok(encoder)
    }

    /// Persist one outcome. The only place ingest writes the database: the
    /// file hash and every embedding row commit together or not at all.
    fn apply(
        &self,
        report: &mut IngestReport,
        outcome: TrackOutcome,
        progress: &dyn Progress,
    ) -> Result<()> {
        match outcome {
            TrackOutcome::Success {
                track_id,
                file_hash,
                embedding,
                warnings,
            } => {
                for warning in &warnings {
                    progress.warn(warning);
                }
                record_embedding(self.db, track_id, &file_hash, &embedding)?;
                report.succeeded += 1;
                report.chunks_written += embedding.chunks.len();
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

/// Persist one track's ingest result as a single unit of work: its file hash
/// in the catalog and its embeddings commit together or not at all.
pub fn record_embedding(
    db: &Db,
    track_id: TrackId,
    file_hash: &str,
    embedding: &TrackEmbedding,
) -> Result<()> {
    let tx = db.transaction()?;
    CatalogRepository::new(&tx).record_file_hash(track_id, file_hash)?;
    EmbeddingRepository::new(&tx).write(track_id, embedding, embedding::VERSION)?;
    tx.commit()?;
    Ok(())
}

/// Tracks decoded at a time when a client names no number. One encoder takes
/// far longer over a track than decoding it does, so a second worker is enough
/// to always have the next track ready.
pub fn default_ingest_jobs() -> usize {
    std::thread::available_parallelism().map_or(1, |cores| cores.get().min(2))
}

/// Embed a track's windows. Workers share the encoder: one each would cost
/// over a gigabyte and still compete for the same accelerator.
fn embed(encoder: &Mutex<AudioEncoder>, chunks: Vec<AudioChunk>) -> Result<TrackEmbedding> {
    // Borrowed, not cloned: a window is about 1 MB.
    let windows: Vec<&[f32]> = chunks.iter().map(|c| c.samples.as_slice()).collect();
    let embeddings = encoder
        .lock()
        .map_err(|_| anyhow!("The listening model crashed on an earlier track"))?
        .encode_windows(&windows)?;
    let rows = chunks
        .iter()
        .zip(embeddings)
        .enumerate()
        .map(|(chunk_index, (chunk, embedding))| ChunkEmbedding {
            chunk_index,
            offset_secs: chunk.offset_secs,
            embedding: embedding.matching,
            tagging: embedding.tagging,
        })
        .collect();
    Ok(TrackEmbedding::from_chunks(rows))
}

/// The outcome of embedding one track, before any database write.
enum TrackOutcome {
    Success {
        track_id: TrackId,
        file_hash: String,
        embedding: TrackEmbedding,
        /// Diagnostic warnings collected while processing.
        warnings: Vec<String>,
    },
    /// The file is absent from disk; the track is skipped.
    Missing { path: String },
    /// Processing failed; the run continues and reports it.
    Failed { path: String, reason: String },
}

/// A completed track's outcome plus its progress weight.
struct Job {
    weight: u64,
    outcome: TrackOutcome,
}

/// Pull tracks from the shared cursor until exhausted or cancelled, sending
/// each outcome to the writer.
fn worker(
    tracks: &[AudioSource],
    next: &AtomicUsize,
    tx: SyncSender<Job>,
    encoder: &Mutex<AudioEncoder>,
    progress: &dyn Progress,
) {
    while !progress.is_cancelled() {
        let index = next.fetch_add(1, Ordering::SeqCst);
        let Some(track) = tracks.get(index) else {
            break;
        };
        let weight = track_duration(track).round() as u64;
        let outcome = process_track(encoder, track);
        if tx.send(Job { weight, outcome }).is_err() {
            break; // the writer is gone; stop pulling work
        }
    }
}

/// Embed one track. No database access, and no failure escapes: one bad track
/// cannot abort the run.
fn process_track(encoder: &Mutex<AudioEncoder>, track: &AudioSource) -> TrackOutcome {
    let path = Path::new(&track.path);
    if !path.exists() {
        return TrackOutcome::Missing {
            path: track.path.clone(),
        };
    }
    embed_file(encoder, track, path).unwrap_or_else(|e| TrackOutcome::Failed {
        path: track.path.clone(),
        reason: format!("{e:#}"),
    })
}

/// Hash the file, decode its windows and embed them.
fn embed_file(
    encoder: &Mutex<AudioEncoder>,
    track: &AudioSource,
    path: &Path,
) -> Result<TrackOutcome> {
    let file_hash = compute_file_hash(path)?;

    // Decode only the spans that get embedded: clamp(floor(duration / 45), 4,
    // 16) chunks across the 5%-95% span, placed from the container's duration.
    let ExtractedChunks {
        chunks,
        duration_secs,
        mut warnings,
    } = extract_chunks_from_file(path)?;
    ensure!(!chunks.is_empty(), "Could not extract any audio chunks");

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

    Ok(TrackOutcome::Success {
        track_id: track.id,
        file_hash,
        embedding: embed(encoder, chunks)?,
        warnings,
    })
}

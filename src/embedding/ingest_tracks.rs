//! Compute and store the embeddings every track is missing.
//!
//! Workers own no database handle: each owns one CLAP encoder, shares the one
//! MuQ encoder, draws tracks from a shared cursor, and hands its result to a
//! single writer on the calling thread. The writer commits one track per
//! transaction, so an interrupted or cancelled run never leaves a track
//! half-written, and re-running picks up exactly the tracks that did not
//! commit.

use anyhow::{Context, Result, anyhow, ensure};
use candle_core::Device;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use crate::catalog::file_hash::compute_file_hash;
use crate::catalog::unreadable_song::UnreadableSong;
use crate::catalog::{CatalogRepository, TrackId};
use crate::embedding;
use crate::embedding::encoder::ClapAudioEncoder;
use crate::embedding::ingest_plan::{IngestPlan, PlannedTrack, track_duration};
use crate::embedding::model_files;
use crate::embedding::muq::{Accelerator, MuqEncoder};
use crate::embedding::muq_repository::{MuqEmbedding, MuqRepository};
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
    /// CLAP chunk embeddings stored.
    pub chunks_written: usize,
    /// Tracks that gained a MuQ embedding.
    pub muq_written: usize,
    /// Whether the run stopped early at the caller's request.
    pub cancelled: bool,
    /// Songs whose file was there but could not be read.
    pub unreadable: Vec<UnreadableSong>,
}

pub struct IngestTracks<'a> {
    db: &'a Db,
    muq_model: Option<PathBuf>,
}

impl<'a> IngestTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self {
            db,
            muq_model: None,
        }
    }

    /// Read the MuQ model from `path` instead of its default location.
    pub fn with_muq_model(self, path: PathBuf) -> Self {
        Self {
            muq_model: Some(path),
            ..self
        }
    }

    /// Decide which embeddings each track needs: those it lacks, or has only
    /// at an older version. `reprocess` takes every embedding of every track.
    pub fn plan(&self, reprocess: bool) -> Result<IngestPlan> {
        IngestPlan::new(self.db.conn(), reprocess)
    }

    /// Embed every planned track with `jobs` workers.
    ///
    /// Progress is weighted by audio seconds. Workers check for cancellation
    /// before taking each track; tracks already in flight still complete and
    /// are written. Fails before the first track when the plan needs MuQ and
    /// its model file is missing.
    pub fn run(
        &self,
        plan: &IngestPlan,
        device: &Device,
        jobs: usize,
        progress: &dyn Progress,
    ) -> Result<IngestReport> {
        let tracks = &plan.tracks;
        let jobs = jobs.max(1);
        progress.start(plan.total_secs().round().max(1.0) as u64);

        let muq = self.load_muq(plan, progress)?;
        let encoders = load_clap_per_worker(plan, jobs, device, progress)?
            .into_iter()
            .map(|clap| Encoders {
                clap,
                muq: muq.as_ref(),
            })
            .collect::<Vec<_>>();

        let next = AtomicUsize::new(0);
        // Bounded so a burst of fast tracks cannot queue unboundedly many
        // results ahead of the writer.
        let (tx, rx) = sync_channel::<Job>(jobs.saturating_mul(2));
        let mut report = IngestReport {
            total: tracks.len(),
            ..IngestReport::default()
        };

        let write_result = std::thread::scope(|scope| {
            let handles: Vec<_> = encoders
                .into_iter()
                .map(|encoders| {
                    let tx = tx.clone();
                    let next = &next;
                    scope.spawn(move || worker(tracks, next, tx, encoders, progress))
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

    fn load_muq(
        &self,
        plan: &IngestPlan,
        progress: &dyn Progress,
    ) -> Result<Option<Mutex<MuqEncoder>>> {
        if !plan.needs_muq() {
            return Ok(None);
        }
        let path = match &self.muq_model {
            Some(path) => path.clone(),
            None => model_files::muq_model_dir()?,
        };
        let encoder = MuqEncoder::load(&path, Accelerator::platform_default())?;
        report_notes(encoder.notes(), progress);
        Ok(Some(Mutex::new(encoder)))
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
                embeddings,
                warnings,
            } => {
                for warning in &warnings {
                    progress.warn(warning);
                }
                record_embeddings(self.db, track_id, &file_hash, &embeddings)?;
                report.succeeded += 1;
                report.chunks_written += embeddings.clap.map_or(0, |clap| clap.chunks.len());
                report.muq_written += usize::from(embeddings.muq.is_some());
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

/// What one ingest computed for a track. `None` is an embedding that was
/// already current, and stays as it is stored.
#[derive(Debug, Clone, Default)]
pub struct ComputedEmbeddings {
    pub clap: Option<TrackEmbedding>,
    pub muq: Option<MuqEmbedding>,
}

/// Persist one track's ingest result as a single unit of work: its file hash
/// in the catalog and its computed embeddings commit together or not at all.
pub fn record_embeddings(
    db: &Db,
    track_id: TrackId,
    file_hash: &str,
    embeddings: &ComputedEmbeddings,
) -> Result<()> {
    let tx = db.transaction()?;
    CatalogRepository::new(&tx).record_file_hash(track_id, file_hash)?;
    if let Some(clap) = &embeddings.clap {
        EmbeddingRepository::new(&tx).write(track_id, clap, embedding::VERSION)?;
    }
    if let Some(muq) = &embeddings.muq {
        MuqRepository::new(&tx).write(track_id, muq, embedding::MUQ_VERSION)?;
    }
    tx.commit()?;
    Ok(())
}

/// One owned CLAP session per worker, so no session is ever aliased — or none
/// at all when every planned track already has its CLAP embedding.
fn load_clap_per_worker(
    plan: &IngestPlan,
    jobs: usize,
    device: &Device,
    progress: &dyn Progress,
) -> Result<Vec<Option<ClapAudioEncoder>>> {
    let needs_clap = plan.needs_clap();
    (0..jobs)
        .map(|_| {
            if !needs_clap {
                return Ok(None);
            }
            let encoder = ClapAudioEncoder::new(device)?;
            report_notes(encoder.notes(), progress);
            Ok(Some(encoder))
        })
        .collect()
}

fn report_notes(notes: &[String], progress: &dyn Progress) {
    for note in notes {
        progress.note(note);
    }
}

/// The encoders one worker embeds with.
struct Encoders<'m> {
    clap: Option<ClapAudioEncoder>,
    /// Shared by every worker: a session each would cost about a gigabyte and
    /// still compete for the same GPU.
    muq: Option<&'m Mutex<MuqEncoder>>,
}

impl Encoders<'_> {
    fn embed(&mut self, track: &PlannedTrack, chunks: &[AudioChunk]) -> Result<ComputedEmbeddings> {
        Ok(ComputedEmbeddings {
            clap: track
                .needs_clap
                .then(|| self.embed_clap(chunks))
                .transpose()?,
            muq: track
                .needs_muq
                .then(|| self.embed_muq(chunks))
                .transpose()?,
        })
    }

    fn embed_clap(&mut self, chunks: &[AudioChunk]) -> Result<TrackEmbedding> {
        let encoder = self
            .clap
            .as_mut()
            .context("The CLAP encoder was not loaded")?;
        let embeddings = encoder.encode_chunks_individually(&waveforms(chunks))?;
        let rows = chunks
            .iter()
            .zip(embeddings)
            .enumerate()
            .map(|(chunk_index, (chunk, embedding))| ChunkEmbedding {
                chunk_index,
                offset_secs: chunk.offset_secs,
                embedding,
            })
            .collect();
        Ok(TrackEmbedding::from_chunks(rows))
    }

    fn embed_muq(&self, chunks: &[AudioChunk]) -> Result<MuqEmbedding> {
        let mut encoder = self
            .muq
            .context("The MuQ encoder was not loaded")?
            .lock()
            .map_err(|_| anyhow!("The MuQ encoder crashed on an earlier track"))?;
        Ok(MuqEmbedding {
            vector: encoder.encode_track(&waveforms(chunks))?,
            window_count: chunks.len(),
        })
    }
}

/// Borrowed, not cloned: a chunk is 1.9 MB.
fn waveforms(chunks: &[AudioChunk]) -> Vec<&[f32]> {
    chunks.iter().map(|c| c.samples.as_slice()).collect()
}

/// The outcome of embedding one track, before any database write.
enum TrackOutcome {
    Success {
        track_id: TrackId,
        file_hash: String,
        embeddings: ComputedEmbeddings,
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
    tracks: &[PlannedTrack],
    next: &AtomicUsize,
    tx: SyncSender<Job>,
    mut encoders: Encoders,
    progress: &dyn Progress,
) {
    while !progress.is_cancelled() {
        let index = next.fetch_add(1, Ordering::SeqCst);
        let Some(track) = tracks.get(index) else {
            break;
        };
        let weight = track_duration(&track.source).round() as u64;
        let outcome = process_track(&mut encoders, track);
        if tx.send(Job { weight, outcome }).is_err() {
            break; // the writer is gone; stop pulling work
        }
    }
}

/// Embed one track. No database access, and no failure escapes: one bad track
/// cannot abort the run.
fn process_track(encoders: &mut Encoders, track: &PlannedTrack) -> TrackOutcome {
    let path = Path::new(&track.source.path);
    if !path.exists() {
        return TrackOutcome::Missing {
            path: track.source.path.clone(),
        };
    }
    embed_file(encoders, track, path).unwrap_or_else(|e| TrackOutcome::Failed {
        path: track.source.path.clone(),
        reason: format!("{e:#}"),
    })
}

/// Hash the file, decode the windows once, and compute what the track needs
/// from them.
fn embed_file(encoders: &mut Encoders, track: &PlannedTrack, path: &Path) -> Result<TrackOutcome> {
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
        track_id: track.source.id,
        file_hash,
        embeddings: encoders.embed(track, &chunks)?,
        warnings,
    })
}

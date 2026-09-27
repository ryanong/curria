//! Compute and store CLAP embeddings for every track that needs them.
//!
//! Workers own no database handle: each owns one encoder, draws tracks from a
//! shared cursor, and hands its result to a single writer on the calling
//! thread. The writer commits one track per transaction, so an interrupted or
//! cancelled run never leaves a track half-written, and re-running picks up
//! exactly the tracks that did not commit.

use anyhow::Result;
use candle_core::Device;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};

use crate::catalog::dedup::compute_file_hash;
use crate::catalog::{AudioSource, CatalogRepository, TrackId};
use crate::embedding;
use crate::embedding::encoder::ClapAudioEncoder;
use crate::embedding::repository::{ChunkEmbedding, EmbeddingRepository, TrackEmbedding};
use crate::infra::db::Db;
use crate::infra::progress::Progress;
use crate::signal::{ExtractedChunks, chunk_count_for_duration, extract_chunks_from_file};

/// Duration assumed for a track whose length is unknown, used only to weight
/// progress.
const ASSUMED_DURATION_SECS: f64 = 300.0;

/// The tracks an ingest will embed, decided before any work starts so a
/// client can show what it is about to cost.
#[derive(Debug, Clone)]
pub struct IngestPlan {
    pub tracks: Vec<AudioSource>,
    /// Present when some tracks were embedded under an older analyzer.
    pub upgrade: Option<UpgradeCost>,
}

impl IngestPlan {
    /// Total audio to process, in seconds; the unit progress is reported in.
    pub fn total_secs(&self) -> f64 {
        self.tracks.iter().map(track_duration).sum()
    }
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

/// What an ingest run did.
#[derive(Debug, Clone, Default)]
pub struct IngestReport {
    pub total: usize,
    pub succeeded: usize,
    pub failed: usize,
    pub chunks_written: usize,
    /// Whether the run stopped early at the caller's request.
    pub cancelled: bool,
}

pub struct IngestTracks<'a> {
    db: &'a Db,
}

impl<'a> IngestTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Decide which tracks to embed.
    ///
    /// A track needs work when it has no stored embedding, or one computed
    /// under an older analyzer version. `reprocess` takes every track.
    pub fn plan(&self, reprocess: bool) -> Result<IngestPlan> {
        let embeddings = EmbeddingRepository::new(self.db.conn());
        let tracks = if reprocess {
            CatalogRepository::new(self.db.conn()).audio_sources()?
        } else {
            embeddings.tracks_needing_embeddings(embedding::VERSION)?
        };
        if tracks.is_empty() {
            return Ok(IngestPlan {
                tracks,
                upgrade: None,
            });
        }

        let stale = embeddings.tracks_with_stale_embeddings(embedding::VERSION)?;
        let upgrade = (!stale.is_empty()).then(|| UpgradeCost {
            stale_tracks: stale.len(),
            audio_secs: stale.iter().map(track_duration).sum(),
            clap_passes: stale
                .iter()
                .map(|t| chunk_count_for_duration(track_duration(t)))
                .sum(),
        });
        Ok(IngestPlan { tracks, upgrade })
    }

    /// Embed every planned track with `jobs` workers.
    ///
    /// Progress is weighted by audio seconds. Workers check for cancellation
    /// before taking each track; tracks already in flight still complete and
    /// are written.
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

        // One owned session per worker: each encoder is created here and moved
        // into its worker thread, so no session is ever aliased.
        let mut encoders = Vec::with_capacity(jobs);
        for _ in 0..jobs {
            let encoder = ClapAudioEncoder::new(device)?;
            for note in encoder.notes() {
                progress.note(note);
            }
            encoders.push(encoder);
        }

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
                .map(|encoder| {
                    let tx = tx.clone();
                    let next = &next;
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

    /// Persist one outcome. The only place ingest writes the database: the
    /// file hash and the embedding rows commit together or not at all.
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
                record_track_embedding(self.db, track_id, &file_hash, &embedding)?;
                report.succeeded += 1;
                report.chunks_written += embedding.chunks.len();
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
}

/// Persist one track's ingest result as a single unit of work: its file hash
/// in the catalog and its embedding rows commit together or not at all.
pub fn record_track_embedding(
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
    Failed(String),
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
    mut encoder: ClapAudioEncoder,
    progress: &dyn Progress,
) {
    while !progress.is_cancelled() {
        let index = next.fetch_add(1, Ordering::SeqCst);
        let Some(track) = tracks.get(index) else {
            break;
        };
        let weight = track_duration(track).round() as u64;
        let outcome = process_track(&mut encoder, track);
        if tx.send(Job { weight, outcome }).is_err() {
            break; // the writer is gone; stop pulling work
        }
    }
}

fn track_duration(track: &AudioSource) -> f64 {
    track
        .duration_secs
        .filter(|d| d.is_finite() && *d > 0.0)
        .unwrap_or(ASSUMED_DURATION_SECS)
}

/// Embed one track: hash, decode, chunk, encode. No database access, and no
/// failure escapes: one bad track cannot abort the run.
fn process_track(encoder: &mut ClapAudioEncoder, track: &AudioSource) -> TrackOutcome {
    let path = Path::new(&track.path);
    if !path.exists() {
        return TrackOutcome::Missing {
            path: track.path.clone(),
        };
    }

    let file_hash = match compute_file_hash(path) {
        Ok(hash) => hash,
        Err(e) => return TrackOutcome::Failed(format!("{e:#}")),
    };

    // Decode only the spans that get embedded: clamp(floor(duration / 45), 4,
    // 16) chunks across the 5%-95% span, placed from the container's duration.
    let ExtractedChunks {
        chunks,
        duration_secs,
        mut warnings,
    } = match extract_chunks_from_file(path) {
        Ok(extracted) => extracted,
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
        .zip(embeddings)
        .enumerate()
        .map(|(index, (chunk, embedding))| ChunkEmbedding {
            chunk_index: index,
            offset_secs: chunk.offset_secs,
            embedding,
        })
        .collect();

    TrackOutcome::Success {
        track_id: track.id,
        file_hash,
        embedding: TrackEmbedding::from_chunks(chunk_rows),
        warnings,
    }
}

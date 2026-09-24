use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;

use crate::analyzer::ANALYZER_VERSION;
use crate::audio::{chunk_count_for_duration, extract_chunks_from_file};
use crate::dedup::compute_file_hash;
use crate::embeddings::{ClapAudioEncoder, homogeneity, mean_embedding};
use crate::store::{ChunkEmbedding, Store, TrackRecord};

/// Duration assumed for a track whose length is unknown, used only to weight
/// the progress bar.
const ASSUMED_DURATION_SECS: f64 = 300.0;

/// Run the ingest command: compute embeddings for all tracks that need them.
///
/// A track needs work when it has no stored embedding, or when its stored
/// embedding was computed under an older [`ANALYZER_VERSION`]. Version
/// mismatches are recomputed without requiring a flag; `--reprocess` forces
/// every track regardless of version.
pub fn run(store: &Store, encoder: &ClapAudioEncoder, reprocess: bool) -> Result<()> {
    let tracks = if reprocess {
        eprintln!("Reprocessing all tracks...");
        store.get_all_tracks(None)?
    } else {
        store.get_tracks_needing_embeddings(ANALYZER_VERSION)?
    };

    if tracks.is_empty() {
        println!(
            "All tracks already have embeddings at analyzer version {}. Nothing to do.",
            ANALYZER_VERSION
        );
        return Ok(());
    }

    let stale = store.get_tracks_with_stale_embeddings(ANALYZER_VERSION)?;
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

    let mut success = 0;
    let mut errors = 0;
    let mut chunks_written = 0usize;

    for (index, track) in tracks.iter().enumerate() {
        let display_name = track
            .title
            .as_deref()
            .unwrap_or_else(|| {
                Path::new(&track.path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&track.path)
            });

        pb.set_message(format!(
            "[{}/{}] {}",
            index + 1,
            tracks.len(),
            display_name
        ));

        let weight = track_duration(track).round() as u64;

        let path = Path::new(&track.path);
        if !path.exists() {
            eprintln!("\nWarning: File not found, skipping: {}", track.path);
            errors += 1;
            pb.inc(weight);
            continue;
        }

        match process_track(store, encoder, track.id, path) {
            Ok(count) => {
                success += 1;
                chunks_written += count;
            }
            Err(e) => {
                eprintln!("\nError processing {}: {}", track.path, e);
                errors += 1;
            }
        }

        pb.inc(weight);
    }

    pb.finish_with_message("Ingestion complete");
    println!(
        "\nIngestion summary: {} succeeded, {} failed, {} total, {} chunk embeddings written (analyzer version {})",
        success,
        errors,
        tracks.len(),
        chunks_written,
        ANALYZER_VERSION
    );

    Ok(())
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
        "\nAnalyzer version upgrade detected (now version {ANALYZER_VERSION}).\n  \
         {} track(s) were embedded under an older analyzer and will be recomputed.\n  \
         One-time cost: {:.1} hours of audio, {} CLAP passes.\n  \
         This run is resumable — an interruption loses only the track in flight.\n  \
         Recommended: back up your database before continuing. There is no \
         forward-compatible path for the new schema on older builds, so rollback \
         means restoring that copy.\n",
        stale.len(),
        audio_secs / 3600.0,
        passes
    );
}

/// Embed one track: decode, chunk, encode each chunk, persist per-chunk rows
/// plus the derived track-level mean and homogeneity score.
///
/// Returns the number of chunk rows written.
fn process_track(
    store: &Store,
    encoder: &ClapAudioEncoder,
    track_id: i64,
    path: &Path,
) -> Result<usize> {
    // Compute file hash
    let hash = compute_file_hash(path)?;
    store.update_file_hash(track_id, &hash)?;

    // Decode only the spans that get embedded: clamp(floor(duration / 45), 4,
    // 16) chunks across the 5%-95% span, placed from the container's duration.
    let (chunks, duration_secs) = extract_chunks_from_file(path)?;
    if chunks.is_empty() {
        anyhow::bail!("Could not extract any audio chunks");
    }

    let expected = chunk_count_for_duration(duration_secs);
    if chunks.len() < expected {
        eprintln!(
            "\nWarning: {} chunks extracted where {} were expected — the 5%-95% span of this \
             {:.0}s track cannot hold more without overlap: {}",
            chunks.len(),
            expected,
            duration_secs,
            path.display()
        );
    }

    // One embedding per chunk. Borrowed, not cloned: a chunk is 1.9 MB.
    let waveforms: Vec<&[f32]> = chunks.iter().map(|c| c.samples.as_slice()).collect();
    let embeddings = encoder.encode_chunks_individually(&waveforms)?;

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

    // Replacing (rather than inserting) keeps re-runs idempotent: an
    // interrupted ingest can never leave duplicate chunk rows behind.
    store.replace_chunk_embeddings(track_id, &chunk_rows, ANALYZER_VERSION)?;

    // Derived track-level values.
    store.upsert_track_embedding(
        track_id,
        &mean_embedding(&embeddings),
        homogeneity(&embeddings),
        chunk_rows.len(),
        ANALYZER_VERSION,
    )?;

    Ok(chunk_rows.len())
}

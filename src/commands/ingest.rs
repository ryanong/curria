use anyhow::Result;
use indicatif::{ProgressBar, ProgressStyle};
use std::path::Path;

use crate::audio::{extract_chunks, load_audio, resample, TARGET_SAMPLE_RATE};
use crate::dedup::compute_file_hash;
use crate::embeddings::ClapAudioEncoder;
use crate::store::Store;

/// Run the ingest command: compute embeddings for all un-embedded tracks.
pub fn run(store: &Store, encoder: &ClapAudioEncoder, reprocess: bool) -> Result<()> {
    let tracks = if reprocess {
        eprintln!("Reprocessing all tracks...");
        store.get_all_tracks(None)?
    } else {
        store.get_tracks_without_embeddings()?
    };

    if tracks.is_empty() {
        println!("All tracks already have embeddings. Nothing to do.");
        return Ok(());
    }

    eprintln!("Processing {} tracks...", tracks.len());

    let pb = ProgressBar::new(tracks.len() as u64);
    pb.set_style(
        ProgressStyle::default_bar()
            .template("{msg}\n{wide_bar} {pos}/{len} [{eta_precise} remaining]")?
            .progress_chars("=> "),
    );

    let mut success = 0;
    let mut errors = 0;

    for track in &tracks {
        let display_name = track
            .title
            .as_deref()
            .unwrap_or_else(|| {
                Path::new(&track.path)
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(&track.path)
            });

        pb.set_message(format!("Processing: {}", display_name));

        let path = Path::new(&track.path);
        if !path.exists() {
            eprintln!("\nWarning: File not found, skipping: {}", track.path);
            errors += 1;
            pb.inc(1);
            continue;
        }

        // Check file extension for AAC warning
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if ext.eq_ignore_ascii_case("aac") || ext.eq_ignore_ascii_case("m4a") {
                eprintln!(
                    "\nWarning: AAC/M4A format has limited support, attempting decode: {}",
                    track.path
                );
            }
        }

        match process_track(store, encoder, track.id, path) {
            Ok(()) => success += 1,
            Err(e) => {
                eprintln!("\nError processing {}: {}", track.path, e);
                errors += 1;
            }
        }

        pb.inc(1);
    }

    pb.finish_with_message("Ingestion complete");
    println!(
        "\nIngestion summary: {} succeeded, {} failed, {} total",
        success,
        errors,
        tracks.len()
    );

    Ok(())
}

fn process_track(
    store: &Store,
    encoder: &ClapAudioEncoder,
    track_id: i64,
    path: &Path,
) -> Result<()> {
    // Compute file hash
    let hash = compute_file_hash(path)?;
    store.update_file_hash(track_id, &hash)?;

    // Load and decode audio
    let (samples, sample_rate) = load_audio(path)?;

    // Resample to 48kHz if needed
    let samples = if sample_rate != TARGET_SAMPLE_RATE {
        resample(&samples, sample_rate, TARGET_SAMPLE_RATE)
    } else {
        samples
    };

    // Extract chunks
    let chunks = extract_chunks(&samples, TARGET_SAMPLE_RATE);
    let chunk_count = chunks.len();

    if chunks.is_empty() {
        anyhow::bail!("Could not extract any audio chunks");
    }

    if chunk_count < 4 {
        eprintln!(
            "\nWarning: Only {} chunks extracted (track may be too short): {}",
            chunk_count,
            path.display()
        );
    }

    // Compute averaged embedding
    let embedding = encoder.encode_chunks(&chunks)?;

    // Store embedding
    store.upsert_embedding(track_id, &embedding, chunk_count)?;

    Ok(())
}

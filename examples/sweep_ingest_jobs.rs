//! Measurement harness for the ingest worker-pool decision (D1/D2/D3).
//!
//! Runs ONE (strategy, jobs) candidate per process invocation and reports wall
//! time (→ tracks/s) and peak resident memory. Peak RSS is monotonic within a
//! process, so a candidate must run in its own process to get a meaningful
//! number: once four sessions are created for the owned-4 cell, `ru_maxrss`
//! stays at that high-water mark even after those sessions are dropped, which
//! would contaminate every later cell. The driver therefore spawns this binary
//! once per cell, repeating the sweep round by round (best-of-Rounds wall time)
//! so background load cannot systematically favour one candidate.
//!
//! Two session strategies:
//! - `owned`: one `ClapAudioEncoder` per worker, never shared. Inference never
//!   contends; memory scales with worker count (~0.66 GB/session).
//! - `mutex`: one `Arc<Mutex<ClapAudioEncoder>>` shared by every worker.
//!   Memory-flat, but inference serialises behind the lock.
//!
//! Workers draw tracks from a shared atomic cursor and run the real per-track
//! pipeline — hash, windowed decode, mel, encode — but never write to the
//! database (as `profile_ingest` does), so the numbers isolate compute from the
//! single-writer cost.
//!
//! Usage (drive the full sweep from a shell loop):
//!
//! ```text
//! cargo run --release --example sweep_ingest_jobs -- \
//!     --db <library.db> --strategy owned --jobs 4 --limit 80
//! ```

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use anyhow::{Context, Result};
use curria::Library;
use curria::catalog::AudioSource;
use curria::catalog::file_hash::compute_file_hash;
use curria::embedding::encoder::{ClapAudioEncoder, detect_device};
use curria::signal::extract_chunks_from_file;

/// Peak resident set size so far, in bytes, for this process.
///
/// `ru_maxrss` is bytes on macOS and kilobytes on Linux; normalise to bytes.
fn peak_rss_bytes() -> u64 {
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut usage) != 0 {
            return 0;
        }
        #[cfg(target_os = "macos")]
        {
            usage.ru_maxrss as u64
        }
        #[cfg(not(target_os = "macos"))]
        {
            (usage.ru_maxrss as u64) * 1024
        }
    }
}

/// A synthetic 10 s chunk, so every encoder pays its one-off allocation and
/// any session compilation before the timed region.
fn warm_chunk() -> Vec<f32> {
    let freq = 220.0f32;
    (0..480_000)
        .map(|i| {
            let t = i as f32 / 48_000.0;
            0.5 * (2.0 * std::f32::consts::PI * freq * t).sin()
        })
        .collect()
}

/// Run the real per-track pipeline for one track. Returns the chunk count
/// processed, or 0 if the track failed (the harness ignores failures; the
/// production path is what isolates them).
fn process_track(track: &AudioSource, encoder: &mut ClapAudioEncoder) -> usize {
    let path = Path::new(&track.path);
    if !path.exists() {
        return 0;
    }
    if compute_file_hash(path).is_err() {
        return 0;
    }
    let Ok(extracted) = extract_chunks_from_file(path) else {
        return 0;
    };
    let chunks = extracted.chunks;
    if chunks.is_empty() {
        return 0;
    }
    let waveforms: Vec<&[f32]> = chunks.iter().map(|c| c.samples.as_slice()).collect();
    if encoder.encode_chunks_individually(&waveforms).is_err() {
        return 0;
    }
    waveforms.len()
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    let db = flag("--db")
        .context("usage: --db <library.db> [--strategy owned|mutex] [--jobs N] [--limit N]")?;
    let strategy = flag("--strategy").unwrap_or_else(|| "owned".to_string());
    let jobs: usize = flag("--jobs").map(|v| v.parse()).transpose()?.unwrap_or(1);
    let limit: usize = flag("--limit")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(80);

    let library = Library::open_with(Path::new(&db), Default::default())?;
    let tracks: Arc<Vec<AudioSource>> = Arc::new(
        library
            .catalog()
            .audio_sources()?
            .into_iter()
            .take(limit)
            .collect(),
    );
    if tracks.is_empty() {
        anyhow::bail!("No tracks in library (or --limit 0)");
    }
    let device = detect_device()?;

    let cursor = AtomicUsize::new(0);
    let start = Instant::now();

    match strategy.as_str() {
        "owned" => {
            let mut encoders = Vec::with_capacity(jobs);
            for _ in 0..jobs {
                encoders.push(ClapAudioEncoder::new(&device)?);
            }
            // One warm-up pass per session, before any timing.
            let warm = warm_chunk();
            for encoder in &mut encoders {
                encoder.encode_chunks_individually(std::slice::from_ref(&warm))?;
            }

            std::thread::scope(|scope| {
                for mut encoder in encoders {
                    let tracks = Arc::clone(&tracks);
                    let cursor = &cursor;
                    scope.spawn(move || {
                        loop {
                            let i = cursor.fetch_add(1, Ordering::SeqCst);
                            if i >= tracks.len() {
                                break;
                            }
                            process_track(&tracks[i], &mut encoder);
                        }
                    });
                }
            });
        }
        "mutex" => {
            let encoder = ClapAudioEncoder::new(&device)?;
            let shared = Arc::new(Mutex::new(encoder));
            {
                let mut encoder = shared.lock().unwrap();
                let warm = warm_chunk();
                encoder.encode_chunks_individually(std::slice::from_ref(&warm))?;
            }

            std::thread::scope(|scope| {
                for _ in 0..jobs {
                    let shared = Arc::clone(&shared);
                    let tracks = Arc::clone(&tracks);
                    let cursor = &cursor;
                    scope.spawn(move || {
                        loop {
                            let i = cursor.fetch_add(1, Ordering::SeqCst);
                            if i >= tracks.len() {
                                break;
                            }
                            let mut encoder = shared.lock().unwrap();
                            process_track(&tracks[i], &mut encoder);
                        }
                    });
                }
            });
        }
        other => anyhow::bail!("unknown --strategy {other} (expected owned or mutex)"),
    }

    let wall = start.elapsed();
    let rss = peak_rss_bytes();
    let tracks_per_s = tracks.len() as f64 / wall.as_secs_f64();

    println!(
        "SWEEP strategy={strategy} jobs={jobs} tracks={} wall_s={:.2} tracks_per_s={:.3} peak_rss_mb={:.0}",
        tracks.len(),
        wall.as_secs_f64(),
        tracks_per_s,
        rss as f64 / 1_000_000.0,
    );
    Ok(())
}

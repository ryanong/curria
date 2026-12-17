//! Break ingest wall time into its phases, so optimization effort can be
//! aimed at whichever one actually dominates.
//!
//! Phases, per track:
//!
//! 1. hash — SHA-256 of the file (I/O bound)
//! 2. decode — `extract_chunks_from_file`: probe the container, seek to each
//!    chunk's window, decode only that window, and resample it
//! 3. mel — `mel_batch`, the parallel STFT + mel front-end over the track's
//!    whole chunk batch
//! 4. encode — `encode_chunks_individually`, which internally redoes the mel
//!    work and then runs ONNX. Inference is therefore reported as
//!    `encode - mel`.
//!
//! Phases 2 and 3 call exactly what `curria ingest` calls, so the split is a
//! property of the pipeline rather than of this harness. Only `mel` is paid
//! twice, which the report repeats as a caveat.
//!
//! Each phase is timed twice: once on the wall clock and once on process CPU
//! time (`getrusage`, user + system). Their ratio is that phase's average
//! parallelism, which is the number that says whether a phase is leaving cores
//! idle. A whole-run ratio cannot: it averages a single-threaded decode
//! against an internally-parallel inference and reports something true of
//! neither.
//!
//! Build with `--features coreml` to see how the same split shifts when the
//! CLAP sessions are offered to CoreML; only the inference row should move.
//!
//! Usage:
//!
//! ```text
//! cargo run --release --example profile_ingest -- --db <library.db> [--limit 20]
//! ```

use anyhow::{Context, Result};
use std::path::Path;
use std::time::{Duration, Instant};

use curria::Library;
use curria::embedding::encoder::{ClapAudioEncoder, detect_device, mel_batch};
use curria::embedding::mel::MelExtractor;
use curria::signal::{ExtractedChunks, extract_chunks_from_file};

/// Process CPU time consumed so far (user + system, all threads).
///
/// Phases here run one at a time on the main thread, so the delta across a
/// phase is that phase's CPU cost including any worker threads it spawned
/// internally — which is exactly what ONNX Runtime's intra-op pool does.
fn cpu_time() -> Duration {
    // SAFETY: `getrusage` only writes into the zeroed `rusage` we hand it.
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_SELF, &mut usage) != 0 {
            return Duration::ZERO;
        }
        let to_duration = |t: libc::timeval| {
            Duration::new(t.tv_sec as u64, (t.tv_usec as u32).saturating_mul(1000))
        };
        to_duration(usage.ru_utime) + to_duration(usage.ru_stime)
    }
}

/// Wall and CPU time for one phase.
#[derive(Default, Clone, Copy)]
struct Phase {
    wall: Duration,
    cpu: Duration,
}

impl Phase {
    /// Average parallelism: CPU seconds burned per wall second.
    fn parallelism(&self) -> f64 {
        if self.wall.is_zero() {
            0.0
        } else {
            self.cpu.as_secs_f64() / self.wall.as_secs_f64()
        }
    }
}

/// Time a closure on both clocks and add the result to `phase`.
fn measure<T>(phase: &mut Phase, f: impl FnOnce() -> T) -> T {
    let cpu_start = cpu_time();
    let wall_start = Instant::now();
    let value = f();
    phase.wall += wall_start.elapsed();
    phase.cpu += cpu_time().saturating_sub(cpu_start);
    value
}

#[derive(Default)]
struct Totals {
    hash: Phase,
    decode: Phase,
    mel: Phase,
    encode: Phase,
    tracks: usize,
    chunks: usize,
    audio_secs: f64,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    let db = flag("--db").context("usage: --db <library.db> [--limit N]")?;
    let limit: usize = flag("--limit")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(20);

    let library = Library::open_with(Path::new(&db), Default::default())?;
    let tracks = library.catalog().audio_sources()?;
    let device = detect_device()?;
    let mut encoder = ClapAudioEncoder::new(&device)?;
    let mel = MelExtractor::new();

    // Encode one chunk before timing anything: the first ONNX run pays
    // one-off allocation (and, under CoreML, model compilation) that would
    // otherwise be charged to whichever track happened to be first.
    if let Some(first) = tracks.first() {
        let chunks = extract_chunks_from_file(Path::new(&first.path))?.chunks;
        if let Some(chunk) = chunks.first() {
            encoder.encode_chunks_individually(std::slice::from_ref(&chunk.samples))?;
        }
    }

    let mut totals = Totals::default();
    let mut whole = Phase::default();
    let run_cpu_start = cpu_time();
    let run_wall_start = Instant::now();

    for track in tracks.iter().take(limit) {
        let path = Path::new(&track.path);

        measure(&mut totals.hash, || {
            curria::catalog::dedup::compute_file_hash(path)
        })?;

        // The decode phase now yields chunks directly: only the spans that
        // get embedded are decoded, so there is no whole-track buffer to
        // slice afterwards.
        let ExtractedChunks {
            chunks,
            duration_secs,
            ..
        } = measure(&mut totals.decode, || extract_chunks_from_file(path))?;

        if chunks.is_empty() {
            continue;
        }
        let waveforms: Vec<&[f32]> = chunks.iter().map(|c| c.samples.as_slice()).collect();

        measure(&mut totals.mel, || mel_batch(&mel, &waveforms));

        measure(&mut totals.encode, || {
            encoder.encode_chunks_individually(&waveforms)
        })?;

        totals.tracks += 1;
        totals.chunks += waveforms.len();
        totals.audio_secs += duration_secs;
    }

    whole.wall = run_wall_start.elapsed();
    whole.cpu = cpu_time().saturating_sub(run_cpu_start);
    report(&totals, whole);
    Ok(())
}

fn report(totals: &Totals, whole: Phase) {
    // The mel cost is paid twice in this harness: once for the measurement
    // above and once inside `encode`. Inference is the remainder.
    let inference = Phase {
        wall: totals.encode.wall.saturating_sub(totals.mel.wall),
        cpu: totals.encode.cpu.saturating_sub(totals.mel.cpu),
    };

    println!("\n{:=<78}", "");
    println!(
        "{} tracks, {} chunks, {:.1} min of audio",
        totals.tracks,
        totals.chunks,
        totals.audio_secs / 60.0
    );
    println!("{:=<78}", "");
    println!(
        "{:<12} {:>10} {:>10} {:>9} {:>12} {:>10}",
        "phase", "wall", "cpu", "share", "per chunk", "parallel"
    );

    let rows = [
        ("hash", totals.hash),
        ("decode", totals.decode),
        ("mel", totals.mel),
        ("inference", inference),
    ];
    for (name, phase) in rows {
        println!(
            "{:<12} {:>9.2}s {:>9.2}s {:>8.1}% {:>11.1}ms {:>9.2}x",
            name,
            phase.wall.as_secs_f64(),
            phase.cpu.as_secs_f64(),
            phase.wall.as_secs_f64() / whole.wall.as_secs_f64() * 100.0,
            phase.wall.as_secs_f64() * 1000.0 / totals.chunks.max(1) as f64,
            phase.parallelism()
        );
    }

    println!(
        "\n{:<12} {:>9.2}s {:>9.2}s {:>8} {:>11.2}s {:>9.2}x  per track",
        "whole run",
        whole.wall.as_secs_f64(),
        whole.cpu.as_secs_f64(),
        "",
        whole.wall.as_secs_f64() / totals.tracks.max(1) as f64,
        whole.parallelism()
    );
    println!(
        "\nNote: `mel` is charged twice by this harness — once standalone to time\n\
         it, once inside `encode` — so wall exceeds the sum of the real phases.\n\
         Shares are of this harness's wall time, not of a real ingest.\n\
         `decode` covers only the windows that get embedded, which is what\n\
         ingest decodes; `audio` below is the track's full duration, so a\n\
         per-minute-of-audio reading of `decode` would be meaningless.\n\
         `parallel` is CPU seconds per wall second: 1.00x means single-threaded."
    );
}

//! Measure listening on this machine: its speed on the Neural Engine and on the
//! CPU, and how well the two agree.
//!
//! ```text
//! cargo run --release --features lab --example listening_speed -- \
//!     --db LIBRARY.db [--limit 20] [--dump DIR]
//! ```
//!
//! `--dump` instead writes each song's 24 kHz windows as raw little-endian
//! `f32` files, for `scripts/export_muq_mulan.py audio --windows DIR`.

use anyhow::{Context, Result};
use std::path::Path;
use std::time::Instant;

use curria::Library;
use curria::embedding::audio_encoder::{Accelerator, AudioEncoder, WindowEmbedding};
use curria::embedding::vectors::cosine_similarity;
use curria::lab::audio_model_dir;
use curria::signal::extract_chunks_from_file;

const DEFAULT_LIMIT: usize = 20;

type Song = Vec<Vec<f32>>;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| {
        let at = args.iter().position(|arg| arg == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let db = flag("--db").context("usage: --db LIBRARY.db [--limit 20] [--dump DIR]")?;
    let limit = flag("--limit").map_or(Ok(DEFAULT_LIMIT), str::parse)?;
    let songs = read_songs(Path::new(db), limit)?;

    if let Some(directory) = flag("--dump") {
        return dump(&songs, Path::new(directory));
    }
    let on_cpu = listen("CPU", Accelerator::Cpu, &songs)?;
    let on_neural_engine = listen("Neural Engine", Accelerator::platform_default(), &songs)?;
    report_agreement(&on_cpu, &on_neural_engine);
    Ok(())
}

/// Songs spread over the library, decoded beforehand so that only listening is
/// timed.
fn read_songs(db: &Path, limit: usize) -> Result<Vec<Song>> {
    let library = Library::open_with(db, Default::default())?;
    let tracks = library.catalog().audio_sources()?;
    let step = (tracks.len() / limit.max(1)).max(1);
    tracks
        .iter()
        .step_by(step)
        .take(limit)
        .map(|track| {
            let extracted = extract_chunks_from_file(Path::new(&track.path))?;
            Ok(extracted.chunks.into_iter().map(|c| c.samples).collect())
        })
        .collect()
}

fn dump(songs: &[Song], directory: &Path) -> Result<()> {
    std::fs::create_dir_all(directory)?;
    for (index, song) in songs.iter().enumerate() {
        let bytes: Vec<u8> = song
            .iter()
            .flatten()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        std::fs::write(directory.join(format!("{index:03}.windows.f32")), bytes)?;
    }
    Ok(())
}

/// The first song is not timed: it pays one-off costs.
fn listen(name: &str, accelerator: Accelerator, songs: &[Song]) -> Result<Vec<WindowEmbedding>> {
    let mut encoder = AudioEncoder::load(&audio_model_dir()?, accelerator)?;
    for note in encoder.notes() {
        println!("{note}");
    }
    let Some((first, rest)) = songs.split_first() else {
        return Ok(Vec::new());
    };
    let mut embeddings = encoder.encode_windows(first)?;
    let start = Instant::now();
    for song in rest {
        embeddings.extend(encoder.encode_windows(song)?);
    }
    let windows: usize = rest.iter().map(Vec::len).sum();
    let per_window = start.elapsed().as_secs_f64() / windows.max(1) as f64;
    println!("{name}: {per_window:.3} s per window over {windows} windows");
    Ok(embeddings)
}

fn report_agreement(some: &[WindowEmbedding], others: &[WindowEmbedding]) {
    let lowest = |vector: fn(&WindowEmbedding) -> &[f32]| {
        some.iter()
            .zip(others)
            .map(|(a, b)| cosine_similarity(vector(a), vector(b)))
            .fold(f32::INFINITY, f32::min)
    };
    println!(
        "Lowest cosine between the two: matching {:.6}, tagging {:.6}",
        lowest(|window| &window.matching),
        lowest(|window| &window.tagging)
    );
}

//! Check the MuQ encoder: its speed and agreement on CoreML against the CPU,
//! and its agreement with the PyTorch model the export came from.
//!
//! ```text
//! cargo run --release --features lab --example muq_encoder -- \
//!     --db <library.db> [--limit 20] [--only cpu|coreml] [--dump DIR]
//! ```
//!
//! Without `--only`, every track is embedded on both and the two vectors are
//! compared. `--dump` writes each track's 24 kHz windows and embedding as raw
//! little-endian `f32` files, so another implementation can embed exactly the
//! same audio.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use curria::Library;
use curria::catalog::AudioSource;
use curria::embedding::encoder::cosine_similarity;
use curria::embedding::muq::{Accelerator, MuqEncoder, to_muq_rate};
use curria::infra::paths::muq_model_path;
use curria::signal::extract_chunks_from_file;

const DEFAULT_LIMIT: usize = 20;

struct Candidate {
    name: &'static str,
    encoder: MuqEncoder,
    elapsed: Duration,
    /// Excluded from the average: the first inference pays one-off costs.
    first_track: Option<Duration>,
}

impl Candidate {
    fn load(name: &'static str, accelerator: Accelerator) -> Result<Self> {
        let start = Instant::now();
        let encoder = MuqEncoder::load(&muq_model_path()?, accelerator)?;
        println!(
            "{name}: loaded in {:.1} s {:?}",
            start.elapsed().as_secs_f64(),
            encoder.notes()
        );
        Ok(Self {
            name,
            encoder,
            elapsed: Duration::ZERO,
            first_track: None,
        })
    }

    fn embed(&mut self, windows: &[Vec<f32>]) -> Result<Vec<f32>> {
        let start = Instant::now();
        let embedding = self.encoder.encode_track(windows)?;
        match self.first_track {
            None => self.first_track = Some(start.elapsed()),
            Some(_) => self.elapsed += start.elapsed(),
        }
        Ok(embedding)
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let db = flag("--db")
        .context("usage: --db <library.db> [--limit N] [--only cpu|coreml] [--dump DIR]")?;
    let limit = flag("--limit")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(DEFAULT_LIMIT);
    let dump = flag("--dump").map(PathBuf::from);

    let mut candidates = candidates(flag("--only").as_deref())?;
    let library = Library::open_with(Path::new(&db), Default::default())?;

    let mut timed_windows = 0usize;
    let mut lowest_agreement = vec![f32::INFINITY; candidates.len()];
    for (index, track) in spread(library.catalog().audio_sources()?, limit)
        .iter()
        .enumerate()
    {
        let windows: Vec<Vec<f32>> = extract_chunks_from_file(Path::new(&track.path))?
            .chunks
            .into_iter()
            .map(|chunk| chunk.samples)
            .collect();
        let embeddings = candidates
            .iter_mut()
            .map(|candidate| candidate.embed(&windows))
            .collect::<Result<Vec<_>>>()?;

        if index > 0 {
            timed_windows += windows.len();
        }
        for (lowest, embedding) in lowest_agreement.iter_mut().zip(&embeddings) {
            *lowest = lowest.min(cosine_similarity(&embeddings[0], embedding));
        }
        if let Some(dir) = &dump {
            write_dump(dir, index, &windows, &embeddings[0])?;
        }
    }

    for (candidate, agreement) in candidates.iter().zip(&lowest_agreement) {
        println!(
            "{}: {:.3} s per window over {timed_windows} windows (first track {:.1} s, excluded), \
             lowest cosine similarity to {} {agreement:.6}",
            candidate.name,
            candidate.elapsed.as_secs_f64() / timed_windows.max(1) as f64,
            candidate.first_track.unwrap_or_default().as_secs_f64(),
            candidates[0].name,
        );
    }
    Ok(())
}

fn candidates(only: Option<&str>) -> Result<Vec<Candidate>> {
    let cpu = || Candidate::load("cpu", Accelerator::Cpu);
    let coreml = || Candidate::load("coreml", Accelerator::CoreMl);
    match only {
        None => Ok(vec![cpu()?, coreml()?]),
        Some("cpu") => Ok(vec![cpu()?]),
        Some("coreml") => Ok(vec![coreml()?]),
        Some(other) => bail!("--only takes cpu or coreml, got {other}"),
    }
}

/// `limit` tracks spaced evenly through the library.
fn spread(tracks: Vec<AudioSource>, limit: usize) -> Vec<AudioSource> {
    let step = (tracks.len() / limit.max(1)).max(1);
    tracks.into_iter().step_by(step).take(limit).collect()
}

fn write_dump(dir: &Path, index: usize, windows: &[Vec<f32>], embedding: &[f32]) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut audio = Vec::new();
    for window in windows {
        audio.extend(to_muq_rate(window)?);
    }
    std::fs::write(
        dir.join(format!("{index:03}.windows.f32")),
        le_bytes(&audio),
    )?;
    std::fs::write(
        dir.join(format!("{index:03}.embedding.f32")),
        le_bytes(embedding),
    )?;
    Ok(())
}

fn le_bytes(values: &[f32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

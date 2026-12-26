//! Time the analysis pass (`AnalyzeTracks`) on a library copy, for a profiler.
//!
//! ```text
//! cargo run --release --features lab --example profile_analyze -- <library.db> [limit] [jobs]
//! ```
use anyhow::Result;
use std::path::Path;
use std::time::Instant;

use curria::Library;
use curria::features::analyze_tracks::{AnalyzeTracks, default_analyze_jobs};
use curria::infra::progress::NoProgress;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let limit: usize = args.get(2).map_or(Ok(12), |a| a.parse())?;
    let jobs: usize = args
        .get(3)
        .map_or(Ok(default_analyze_jobs()), |a| a.parse())?;
    let library = Library::open_with(Path::new(&args[1]), Default::default())?;
    let analyze = AnalyzeTracks::new(library.db());
    let mut plan = analyze.plan(true)?;
    plan.tracks.retain(|t| Path::new(&t.source.path).exists());
    plan.tracks.truncate(limit);
    let audio_min = plan.total_secs() / 60.0;
    let started = Instant::now();
    let report = analyze.run(&plan, jobs, &NoProgress)?;
    let wall = started.elapsed().as_secs_f64();
    println!(
        "{} tracks, {:.1} min audio, {} jobs: {:.2}s wall, {:.2}s/track, {:.0}x realtime",
        report.succeeded,
        audio_min,
        jobs,
        wall,
        wall / report.succeeded.max(1) as f64,
        audio_min * 60.0 / wall
    );
    Ok(())
}

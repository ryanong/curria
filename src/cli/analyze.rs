use anyhow::Result;

use crate::cli::progress::TerminalProgress;
use crate::features;
use crate::library::Library;

pub fn run(library: &Library, reprocess: bool, jobs: usize) -> Result<()> {
    if reprocess {
        eprintln!("Recomputing features for all tracks...");
    }
    let analyze = library.analyze();
    let plan = analyze.plan(reprocess)?;
    if plan.tracks.is_empty() {
        println!(
            "All tracks already have computed features at version {} and an intensity curve. Nothing to do.",
            features::VERSION
        );
        return Ok(());
    }
    eprintln!(
        "Analysing {} track(s), {:.1} hours of audio...",
        plan.tracks.len(),
        plan.total_secs() / 3600.0
    );
    eprintln!(
        "{} track(s) need an intensity curve.",
        plan.tracks_needing_intensity()
    );

    let progress = TerminalProgress::audio_bar(plan.tracks.len())?;
    let report = analyze.run(&plan, jobs, &progress)?;
    progress.finish("Analysis complete");
    println!(
        "\nAnalysis summary: {} succeeded, {} failed, {} total (feature version {})",
        report.succeeded,
        report.failed,
        report.total,
        features::VERSION
    );
    Ok(())
}

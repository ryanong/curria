use anyhow::Result;

use crate::cli::progress::TerminalProgress;
use crate::embedding;
use crate::embedding::encoder::{describe_device, detect_device};
use crate::embedding::ingest_tracks::UpgradeCost;
use crate::library::Library;

pub fn run(library: &Library, reprocess: bool, jobs: usize) -> Result<()> {
    let device = detect_device()?;
    eprintln!("{}", describe_device(&device));

    if reprocess {
        eprintln!("Reprocessing all tracks...");
    }
    let ingest = library.ingest();
    let plan = ingest.plan(reprocess)?;
    if plan.tracks.is_empty() {
        println!(
            "All tracks already have embeddings at analyzer version {}. Nothing to do.",
            embedding::VERSION
        );
        return Ok(());
    }
    if let Some(upgrade) = &plan.upgrade {
        print_upgrade_cost(upgrade);
    }
    eprintln!("Processing {} tracks...", plan.tracks.len());

    let progress = TerminalProgress::audio_bar(plan.tracks.len())?;
    let report = ingest.run(&plan, &device, jobs, &progress)?;
    progress.finish("Ingestion complete");
    println!(
        "\nIngestion summary: {} succeeded, {} failed, {} total, {} chunk embeddings written (analyzer version {})",
        report.succeeded,
        report.failed,
        report.total,
        report.chunks_written,
        embedding::VERSION
    );
    Ok(())
}

/// Tell the user what a one-time analyzer upgrade is going to cost, and to
/// back up the database, before any work begins.
fn print_upgrade_cost(upgrade: &UpgradeCost) {
    eprintln!(
        "\nAnalyzer version upgrade detected (now version {}).\n  \
         {} track(s) were embedded under an older analyzer and will be recomputed.\n  \
         One-time cost: {:.1} hours of audio, {} CLAP passes.\n  \
         This run is resumable — an interruption loses only the track in flight.\n  \
         Recommended: back up your database before continuing. There is no \
         forward-compatible path for the new schema on older builds, so rollback \
         means restoring that copy.\n",
        embedding::VERSION,
        upgrade.stale_tracks,
        upgrade.audio_secs / 3600.0,
        upgrade.clap_passes
    );
}

use anyhow::Result;

use crate::cli::progress::TerminalProgress;
use crate::embedding;
use crate::embedding::encoder::{describe_device, detect_device};
use crate::embedding::ingest_plan::{MuqTopUpCost, UpgradeCost};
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
            "All tracks already have CLAP embeddings at analyzer version {} and MuQ embeddings \
             at version {}. Nothing to do.",
            embedding::VERSION,
            embedding::MUQ_VERSION
        );
        return Ok(());
    }
    if let Some(upgrade) = &plan.upgrade {
        print_upgrade_cost(upgrade);
    }
    if let Some(top_up) = &plan.muq_top_up {
        print_muq_top_up_cost(top_up);
    }
    eprintln!("Processing {} tracks...", plan.tracks.len());

    let progress = TerminalProgress::audio_bar(plan.tracks.len())?;
    let report = ingest.run(&plan, &device, jobs, &progress)?;
    progress.finish("Ingestion complete");
    println!(
        "\nIngestion summary: {} succeeded, {} failed, {} total, {} CLAP chunk embeddings written (analyzer version {}), {} MuQ embeddings written (version {})",
        report.succeeded,
        report.failed,
        report.total,
        report.chunks_written,
        embedding::VERSION,
        report.muq_written,
        embedding::MUQ_VERSION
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

/// Tell the user what adding MuQ embeddings to an ingested library is going to
/// cost before any work begins.
fn print_muq_top_up_cost(top_up: &MuqTopUpCost) {
    eprintln!(
        "\n{} track(s) have no current MuQ embedding, which the classifier needs.\n  \
         One-time cost: {:.1} hours of audio, {} MuQ passes.\n  \
         Their CLAP embeddings are current and will not be recomputed.\n  \
         This run is resumable — an interruption loses only the tracks in flight.\n",
        top_up.tracks,
        top_up.audio_secs / 3600.0,
        top_up.muq_passes
    );
}

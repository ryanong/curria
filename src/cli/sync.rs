use anyhow::Result;

use crate::catalog::home::SkipReason;
use crate::catalog::sync_library::SyncReport;
use crate::library::Library;

pub fn run(library: &Library) -> Result<()> {
    let report = library.sync().run()?;
    present(&report);
    Ok(())
}

fn present(report: &SyncReport) {
    println!(
        "Synced: {} added, {} updated, {} restored, {} no longer in the home. {} playlists read.",
        report.added, report.updated, report.restored, report.marked_absent, report.playlists_read
    );
    print_skips(report);
    for change in &report.training {
        if change.orphaned {
            println!(
                "  '{}': its playlist is gone from the home; {} examples withdrawn.",
                change.label, change.left
            );
            continue;
        }
        if change.changed() {
            println!(
                "  '{}': {} joined, {} left.",
                change.label, change.joined, change.left
            );
        }
        if !change.conflicts.is_empty() {
            println!(
                "  '{}': {} tracks in the playlist are rated as not fitting it. Remove them from the playlist, \
                 or re-rate them with 'curria label'.",
                change.label,
                change.conflicts.len()
            );
        }
    }
}

fn print_skips(report: &SyncReport) {
    let cloud_only = report
        .skipped
        .iter()
        .filter(|s| s.reason == SkipReason::CloudOnly)
        .count();
    if cloud_only > 0 {
        println!("Skipped {cloud_only} cloud-only tracks (no local file).");
    }
    for skip in report
        .skipped
        .iter()
        .filter(|s| s.reason != SkipReason::CloudOnly)
    {
        let reason = match &skip.reason {
            SkipReason::FileNotFound => "file not found".to_string(),
            SkipReason::Protected => "copy-protected".to_string(),
            SkipReason::Unreadable(why) => why.clone(),
            SkipReason::CloudOnly => unreachable!("filtered above"),
        };
        println!("Skipped {}: {reason}", skip.entry);
    }
}

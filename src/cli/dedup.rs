use anyhow::Result;
use std::io::{self, Write};

use crate::library::Library;

pub fn run(library: &Library, similarity_threshold: f32, confirm: bool) -> Result<()> {
    let report = library.find_duplicates().run(similarity_threshold)?;

    if report.tracks.is_empty() {
        println!("No tracks in database.");
        return Ok(());
    }

    eprintln!("Scanning {} tracks for duplicates...", report.tracks.len());
    eprintln!("Layer 1: Checking file hashes...");
    eprintln!("Layer 2: Checking metadata fingerprints...");
    eprintln!(
        "Layer 3: Checking embedding similarity (threshold: {})...",
        similarity_threshold
    );

    if report.groups.is_empty() {
        println!("\nNo duplicates found.");
        return Ok(());
    }

    let catalog = library.catalog();
    // Print report
    println!("\nDuplicate Report ({} groups found):", report.groups.len());
    println!("{:-<80}", "");

    for (group_idx, group) in report.groups.iter().enumerate() {
        println!(
            "\nGroup {} [{}]{}",
            group_idx + 1,
            group.method,
            group
                .similarity
                .map(|s| format!(" (similarity: {:.4})", s))
                .unwrap_or_default()
        );

        for (i, &track_id) in group.track_ids.iter().enumerate() {
            if let Some(track) = report.track(track_id) {
                let title = track.tags.title.as_deref().unwrap_or("(unknown)");
                let artist = track.tags.artist.as_deref().unwrap_or("(unknown)");
                let bpm = track
                    .tags
                    .bpm
                    .map(|b| format!("{:.0} BPM", b))
                    .unwrap_or_default();

                println!(
                    "  {}. [ID {}] {} - {} {}",
                    i + 1,
                    track_id,
                    artist,
                    title,
                    bpm
                );
                println!("     Path: {}", track.path());
            }
        }
    }

    // Interactive confirmation
    if confirm {
        println!("\n{:-<80}", "");
        println!("Interactive dedup mode. For each group, select which copy to KEEP.");
        println!(
            "All other copies will be removed from the database (files on disk are NOT deleted).\n"
        );

        for (group_idx, group) in report.groups.iter().enumerate() {
            println!("Group {} [{}]:", group_idx + 1, group.method,);

            for (i, &track_id) in group.track_ids.iter().enumerate() {
                if let Some(track) = report.track(track_id) {
                    let title = track.tags.title.as_deref().unwrap_or("(unknown)");
                    let artist = track.tags.artist.as_deref().unwrap_or("(unknown)");
                    println!("  {}. {} - {} ({})", i + 1, artist, title, track.path());
                }
            }

            print!(
                "Keep which copy? (1-{}, or 's' to skip): ",
                group.track_ids.len()
            );
            io::stdout().flush()?;

            let mut input = String::new();
            io::stdin().read_line(&mut input)?;
            let input = input.trim();

            if input.eq_ignore_ascii_case("s") {
                println!("Skipped.\n");
                continue;
            }

            if let Ok(choice) = input.parse::<usize>() {
                if choice >= 1 && choice <= group.track_ids.len() {
                    let keep_id = group.track_ids[choice - 1];
                    for &track_id in &group.track_ids {
                        if track_id != keep_id {
                            catalog.remove_track(track_id)?;
                            println!("  Removed track ID {} from database.", track_id);
                        }
                    }
                    println!("  Kept track ID {}.\n", keep_id);
                } else {
                    println!("Invalid choice, skipping.\n");
                }
            } else {
                println!("Invalid input, skipping.\n");
            }
        }

        println!("Dedup complete.");
    } else {
        println!("\nRun with --confirm to interactively resolve duplicates.");
    }

    Ok(())
}

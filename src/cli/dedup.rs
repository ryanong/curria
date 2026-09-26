use anyhow::Result;
use std::io::{self, Write};

use crate::catalog::dedup::{
    find_embedding_duplicates, find_hash_duplicates, find_metadata_duplicates,
    merge_duplicate_groups,
};
use crate::store::Store;

/// Run the dedup command.
pub fn run(store: &Store, similarity_threshold: f32, confirm: bool) -> Result<()> {
    let tracks = store.get_all_tracks_for_dedup()?;

    if tracks.is_empty() {
        println!("No tracks in database.");
        return Ok(());
    }

    eprintln!("Scanning {} tracks for duplicates...", tracks.len());

    // Layer 1: File hash duplicates
    eprintln!("Layer 1: Checking file hashes...");
    let hash_dupes = find_hash_duplicates(&tracks);

    // Layer 2: Metadata duplicates
    eprintln!("Layer 2: Checking metadata fingerprints...");
    let meta_dupes = find_metadata_duplicates(&tracks);

    // Layer 3: Embedding similarity
    eprintln!("Layer 3: Checking embedding similarity (threshold: {})...", similarity_threshold);
    let embeddings = store.load_all_embeddings()?;
    let emb_dupes = find_embedding_duplicates(&embeddings, similarity_threshold);

    // Merge all groups
    let mut all_groups = Vec::new();
    all_groups.extend(hash_dupes);
    all_groups.extend(meta_dupes);
    all_groups.extend(emb_dupes);
    let groups = merge_duplicate_groups(all_groups);

    if groups.is_empty() {
        println!("\nNo duplicates found.");
        return Ok(());
    }

    // Print report
    println!("\nDuplicate Report ({} groups found):", groups.len());
    println!("{:-<80}", "");

    for (group_idx, group) in groups.iter().enumerate() {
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
            if let Some(track) = tracks.iter().find(|t| t.id == track_id) {
                let title = track.title.as_deref().unwrap_or("(unknown)");
                let artist = track.artist.as_deref().unwrap_or("(unknown)");
                let bpm = track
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
                println!("     Path: {}", track.path);
            }
        }
    }

    // Interactive confirmation
    if confirm {
        println!("\n{:-<80}", "");
        println!("Interactive dedup mode. For each group, select which copy to KEEP.");
        println!("All other copies will be removed from the database (files on disk are NOT deleted).\n");

        for (group_idx, group) in groups.iter().enumerate() {
            println!(
                "Group {} [{}]:",
                group_idx + 1,
                group.method,
            );

            for (i, &track_id) in group.track_ids.iter().enumerate() {
                if let Some(track) = tracks.iter().find(|t| t.id == track_id) {
                    let title = track.title.as_deref().unwrap_or("(unknown)");
                    let artist = track.artist.as_deref().unwrap_or("(unknown)");
                    println!("  {}. {} - {} ({})", i + 1, artist, title, track.path);
                }
            }

            print!("Keep which copy? (1-{}, or 's' to skip): ", group.track_ids.len());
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
                            store.remove_track(track_id)?;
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
        println!(
            "\nRun with --confirm to interactively resolve duplicates."
        );
    }

    Ok(())
}

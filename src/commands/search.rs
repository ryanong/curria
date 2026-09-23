use anyhow::Result;

use crate::embeddings::{ClapTextEncoder, detect_device};
use crate::search::{SearchFilters, rank_by_similarity};
use crate::store::Store;

/// Run the search command.
pub fn run(
    store: &Store,
    query: &str,
    limit: usize,
    filters: SearchFilters,
) -> Result<()> {
    eprintln!("Encoding query: \"{}\"", query);

    let device = detect_device()?;
    let text_encoder = ClapTextEncoder::new(&device)?;
    let query_embedding = text_encoder.encode_text(query)?;

    // Load all embeddings
    let all_embeddings = store.load_all_embeddings()?;

    if all_embeddings.is_empty() {
        println!("No embeddings in database. Run 'curria ingest' first.");
        return Ok(());
    }

    // Load all tracks for metadata
    let all_tracks = store.get_all_tracks(None)?;

    // Apply label filter if specified
    let filtered_tracks = if let Some(ref label) = filters.label {
        store.get_all_tracks(Some(label))?
    } else {
        all_tracks.clone()
    };

    // Apply metadata filters
    let filtered_tracks: Vec<_> = filtered_tracks
        .into_iter()
        .filter(|t| filters.matches(t))
        .collect();

    // Filter embeddings to only include filtered tracks
    let filtered_ids: std::collections::HashSet<i64> =
        filtered_tracks.iter().map(|t| t.id).collect();
    let filtered_embeddings: Vec<_> = all_embeddings
        .into_iter()
        .filter(|(id, _)| filtered_ids.contains(id))
        .collect();

    if filtered_embeddings.is_empty() {
        println!("No tracks match the specified filters.");
        return Ok(());
    }

    // Rank by similarity
    let results = rank_by_similarity(
        &query_embedding,
        &filtered_embeddings,
        &filtered_tracks,
        limit,
    );

    // Print results table
    println!(
        "\n{:<5} {:<30} {:<25} {:>6} {:>5} {:<15} {:>8}",
        "Rank", "Title", "Artist", "BPM", "Key", "Labels", "Score"
    );
    println!("{:-<96}", "");

    for (i, result) in results.iter().enumerate() {
        let title = result
            .track
            .title
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(28)
            .collect::<String>();
        let artist = result
            .track
            .artist
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(23)
            .collect::<String>();
        let bpm = result
            .track
            .bpm
            .map(|b| format!("{:.0}", b))
            .unwrap_or_else(|| "-".to_string());
        let key = result
            .track
            .key
            .as_deref()
            .unwrap_or("-");

        // Get labels for this track, de-duplicating manual/predicted repeats
        let labels = store
            .get_labels_for_track(result.track.id)
            .unwrap_or_default();
        let mut label_names: Vec<&str> = Vec::new();
        for label in &labels {
            if !label_names.contains(&label.label.as_str()) {
                label_names.push(label.label.as_str());
            }
        }
        let label_str = label_names.join(", ");
        let label_display: String = label_str.chars().take(13).collect();

        println!(
            "{:<5} {:<30} {:<25} {:>6} {:>5} {:<15} {:>7.4}",
            i + 1,
            title,
            artist,
            bpm,
            key,
            label_display,
            result.score
        );
    }

    println!("\n{} results returned.", results.len());

    Ok(())
}

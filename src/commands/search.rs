use anyhow::Result;

use crate::audio::format_offset;
use crate::embeddings::{ClapTextEncoder, detect_device};
use crate::search::{RankMode, SearchFilters, rank_by_max_pool, rank_by_similarity};
use crate::store::Store;

/// Run the search command.
pub fn run(
    store: &Store,
    query: &str,
    limit: usize,
    filters: SearchFilters,
    mode: RankMode,
) -> Result<()> {
    eprintln!("Encoding query: \"{}\"", query);

    let device = detect_device()?;
    let text_encoder = ClapTextEncoder::new(&device)?;
    let query_embedding = text_encoder.encode_text(query)?;

    // Load all tracks for metadata
    let all_tracks = store.get_all_tracks(None)?;

    // Apply label filter if specified
    let filtered_tracks = if let Some(ref label) = filters.label {
        store.get_all_tracks(Some(label))?
    } else {
        all_tracks
    };

    // Apply metadata filters. These are tag-derived values, used for filtering
    // and display only — never as model features.
    let filtered_tracks: Vec<_> = filtered_tracks
        .into_iter()
        .filter(|t| filters.matches(t))
        .collect();

    let filtered_ids: std::collections::HashSet<i64> =
        filtered_tracks.iter().map(|t| t.id).collect();

    let results = match mode {
        RankMode::MeanPool => {
            // Track-level means only: no per-chunk rows are read, so the
            // default path costs the same as before per-chunk storage.
            let embeddings: Vec<(i64, Vec<f32>)> = store
                .load_all_embeddings()?
                .into_iter()
                .filter(|(id, _)| filtered_ids.contains(id))
                .collect();

            if embeddings.is_empty() {
                println!("No embeddings match. Run 'curria ingest' first, or relax the filters.");
                return Ok(());
            }

            rank_by_similarity(&query_embedding, &embeddings, &filtered_tracks, limit)
        }
        RankMode::MaxPool => {
            let chunks: Vec<_> = store
                .load_all_chunk_embeddings()?
                .into_iter()
                .filter(|c| filtered_ids.contains(&c.track_id))
                .collect();

            if chunks.is_empty() {
                println!(
                    "No per-chunk embeddings match. Section search needs tracks ingested by \
                     this build; run 'curria ingest'."
                );
                return Ok(());
            }

            rank_by_max_pool(&query_embedding, &chunks, &filtered_tracks, limit)
        }
    };

    // Print results table. BPM/Key are tag-derived; Homog. is audio-derived.
    println!(
        "\n{:<5} {:<30} {:<25} {:>7} {:>7} {:<15} {:>8} {:>8} {:>7}",
        "Rank", "Title", "Artist", "BPM~", "Key~", "Labels", "Score", "At", "Homog."
    );
    println!("{:-<122}", "");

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
        // BPM and key shown here come from file tags where present.
        let bpm = result
            .track
            .bpm
            .map(|b| format!("{:.0}", b))
            .unwrap_or_else(|| "-".to_string());
        let key = result.track.key.as_deref().unwrap_or("-");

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

        // Only section search has a meaningful offset to report.
        let at = result
            .matched_offset_secs
            .map(format_offset)
            .unwrap_or_else(|| "-".to_string());

        // Blank where undefined (a single-chunk track has no pairwise
        // similarity to average).
        let homogeneity = store
            .get_track_embedding_info(result.track.id)
            .ok()
            .flatten()
            .and_then(|info| info.homogeneity)
            .map(|h| format!("{:.2}", h))
            .unwrap_or_default();

        println!(
            "{:<5} {:<30} {:<25} {:>7} {:>7} {:<15} {:>7.4} {:>8} {:>7}",
            i + 1,
            title,
            artist,
            bpm,
            key,
            label_display,
            result.score,
            at,
            homogeneity
        );
    }

    let mode_note = match mode {
        RankMode::MeanPool => "whole-track similarity (mean of chunk embeddings)",
        RankMode::MaxPool => "best-matching section (max over chunk embeddings)",
    };
    println!("\n{} results returned, ranked by {}.", results.len(), mode_note);
    println!(
        "Columns marked ~ (BPM, Key) are read from file tags and are used for \
         filtering and display only; ranking is audio-derived. Homog. is the mean \
         pairwise similarity between a track's chunks — blank where undefined."
    );

    Ok(())
}

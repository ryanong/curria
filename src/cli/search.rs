use std::collections::HashMap;

use anyhow::Result;

use crate::features::AudioFeatures;
use crate::signal::format_offset;
use crate::embedding::encoder::{ClapTextEncoder, detect_device};
use crate::search::{
    RankMode, SearchFilters, explain_track, rank_by_max_pool, rank_by_similarity,
};
use crate::store::Store;

/// Run the search command.
pub fn run(
    store: &Store,
    query: &str,
    limit: usize,
    filters: SearchFilters,
    mode: RankMode,
    explain: bool,
) -> Result<()> {
    eprintln!("Encoding query: \"{}\"", query);

    let device = detect_device()?;
    let text_encoder = ClapTextEncoder::new(&device)?;
    let query_embedding = text_encoder.encode_text(query)?;

    // Computed features, keyed by track, for filtering and display. Rows at an
    // older analyzer version are still measurements, and search does not gate
    // on version the way training does.
    let computed: HashMap<i64, AudioFeatures> = store
        .load_all_audio_features()?
        .into_iter()
        .map(|(id, _version, features)| (id, features))
        .collect();

    // Load all tracks for metadata
    let all_tracks = store.get_all_tracks(None)?;

    // Apply label filter if specified
    let filtered_tracks = if let Some(ref label) = filters.label {
        store.get_all_tracks(Some(label))?
    } else {
        all_tracks
    };

    // Apply the remaining filters. Tempo, Camelot, dynamics and pulse filters
    // read computed features; key and genre remain tag-derived.
    let filtered_tracks: Vec<_> = filtered_tracks
        .into_iter()
        .filter(|t| filters.matches(t, computed.get(&t.id)))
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

    // Print results table. Columns marked ~ are tag-derived; those marked *
    // are computed from the audio. Where both exist for the same property they
    // are shown side by side so a disagreement is visible rather than hidden.
    println!(
        "\n{:<5} {:<28} {:<22} {:>7} {:>7} {:>7} {:>7} {:<15} {:>7} {:>8} {:>7}",
        "Rank", "Title", "Artist", "BPM~", "BPM*", "Key~", "Key*", "Labels", "Score", "At", "Homog."
    );
    println!("{:-<130}", "");

    for (i, result) in results.iter().enumerate() {
        let title = result
            .track
            .title
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(26)
            .collect::<String>();
        let artist = result
            .track
            .artist
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(20)
            .collect::<String>();

        // Tag-derived BPM and key, where the file carried them.
        let bpm_tag = result
            .track
            .bpm
            .map(|b| format!("{b:.0}"))
            .unwrap_or_else(|| "-".to_string());
        let key_tag = result.track.key.as_deref().unwrap_or("-");

        // Computed tempo and key, withheld where the estimator was unsure.
        let features = computed.get(&result.track.id);
        let bpm_computed = features
            .filter(|f| f.has_pulse())
            .and_then(|f| f.primary_tempo())
            .map(|b| format!("{b:.0}"))
            .unwrap_or_else(|| "-".to_string());
        let key_computed = features
            .and_then(|f| f.camelot())
            .and_then(|camelot| {
                features
                    .and_then(|f| f.overall_key())
                    .map(|(tonic, major)| {
                        format!("{camelot} {}", crate::features::audio_features::key_name(tonic, major))
                    })
            })
            .unwrap_or_else(|| "-".to_string());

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
            .map(|h| format!("{h:.2}"))
            .unwrap_or_default();

        println!(
            "{:<5} {:<28} {:<22} {:>7} {:>7} {:>7} {:>7} {:<15} {:>7.4} {:>8} {:>7}",
            i + 1,
            title,
            artist,
            bpm_tag,
            bpm_computed,
            key_tag,
            key_computed,
            label_display,
            result.score,
            at,
            homogeneity
        );
    }

    // Grounded match explanations (9.5/9.6). The ranking itself is embedding
    // similarity; what follows is the track's measurable description, with
    // undefined features omitted rather than substituted.
    if explain {
        println!("\nMatch explanations (computed features; undefined values omitted):");
        for (i, result) in results.iter().enumerate() {
            let Some(features) = computed.get(&result.track.id) else {
                continue;
            };
            let title = result
                .track
                .title
                .as_deref()
                .unwrap_or("(unknown)")
                .chars()
                .take(26)
                .collect::<String>();
            println!("  {:<4} {:<28} {}", i + 1, title, explain_track(features));
        }
    }

    let mode_note = match mode {
        RankMode::MeanPool => "whole-track similarity (mean of chunk embeddings)",
        RankMode::MaxPool => "best-matching section (max over chunk embeddings)",
    };
    println!("\n{} results returned, ranked by {}.", results.len(), mode_note);
    println!(
        "Columns marked ~ (BPM, Key) are read from file tags; columns marked * are \
         computed from the audio. Tempo, Camelot, dynamics and pulse filters use \
         computed values across the whole library. Homog. is the mean pairwise \
         similarity between a track's chunks — blank where undefined."
    );

    Ok(())
}

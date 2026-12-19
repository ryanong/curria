use anyhow::Result;

use crate::catalog::Label;
use crate::features::audio_features::key_name;
use crate::library::Library;
use crate::search::query::Unwanted;
use crate::search::search_library::{SearchHit, SearchOutcome};
use crate::search::{RankMode, SearchFilters, explain_track};
use crate::signal::format_offset;

pub fn run(
    library: &Library,
    query: &str,
    limit: usize,
    filters: &SearchFilters,
    mode: RankMode,
    explain: bool,
) -> Result<()> {
    eprintln!("Encoding query: \"{}\"", query);
    let report = library.search().run(query, limit, filters, mode)?;
    for note in &report.notes {
        eprintln!("{note}");
    }
    for term in &report.unwanted {
        println!("{}", describe_unwanted(term));
    }

    match report.outcome {
        SearchOutcome::NoEmbeddings => {
            match mode {
                RankMode::MeanPool => {
                    println!(
                        "No embeddings match. Run 'curria ingest' first, or relax the filters."
                    )
                }
                RankMode::MaxPool => println!(
                    "No per-chunk embeddings match. Section search needs tracks ingested by \
                     this build; run 'curria ingest'."
                ),
            }
            Ok(())
        }
        SearchOutcome::Ranked(hits) => {
            print_results(
                &hits,
                describe_order(&report.unwanted, &hits, mode),
                explain,
            );
            Ok(())
        }
    }
}

fn describe_unwanted(term: &Unwanted) -> String {
    match term {
        Unwanted::Sound(sound) => format!("Tracks like \"{sound}\" rank lower."),
        Unwanted::Tag(name) => {
            format!("Tracks you tagged {name} are excluded; unrated suggestions stay.")
        }
        Unwanted::SoundTag(term) => format!("Tracks with the sound tag \"{term}\" are excluded."),
    }
}

fn describe_order(unwanted: &[Unwanted], hits: &[SearchHit], mode: RankMode) -> String {
    if hits.iter().all(|hit| hit.result.score.is_none()) {
        return "least similarity to the unwanted sounds".to_string();
    }
    let wanted = match mode {
        RankMode::MeanPool => "whole-track similarity (mean of chunk embeddings)",
        RankMode::MaxPool => "best-matching section (max over chunk embeddings)",
    };
    if unwanted
        .iter()
        .any(|term| matches!(term, Unwanted::Sound(_)))
    {
        return format!(
            "{wanted}, less similarity to the unwanted sounds. Score covers the wanted words \
             only, so it may not fall steadily"
        );
    }
    wanted.to_string()
}

/// Every label in full, so a partly one is never cut off and read as a yes.
fn describe_labels(labels: &[Label]) -> String {
    labels
        .iter()
        .map(describe_label)
        .collect::<Vec<_>>()
        .join(", ")
}

fn describe_label(label: &Label) -> String {
    if label.is_partly() {
        return format!("partly {}", label.name);
    }
    label.name.clone()
}

fn print_results(hits: &[SearchHit], order: String, explain: bool) {
    // Print results table. Columns marked ~ are tag-derived; those marked *
    // are computed from the audio. Where both exist for the same property they
    // are shown side by side so a disagreement is visible rather than hidden.
    println!(
        "\n{:<5} {:<28} {:<22} {:>7} {:>7} {:>7} {:>7} {:<15} {:>7} {:>8} {:>7}",
        "Rank",
        "Title",
        "Artist",
        "BPM~",
        "BPM*",
        "Key~",
        "Key*",
        "Labels",
        "Score",
        "At",
        "Homog."
    );
    println!("{:-<130}", "");

    for (i, hit) in hits.iter().enumerate() {
        let result = &hit.result;
        let title = result
            .track
            .tags
            .title
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(26)
            .collect::<String>();
        let artist = result
            .track
            .tags
            .artist
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(20)
            .collect::<String>();

        // Tag-derived BPM and key, where the file carried them.
        let bpm_tag = result
            .track
            .tags
            .bpm
            .map(|b| format!("{b:.0}"))
            .unwrap_or_else(|| "-".to_string());
        let key_tag = result.track.tags.key.as_deref().unwrap_or("-");

        // Computed tempo and key, withheld where the estimator was unsure.
        let features = hit.computed.as_ref();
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
                    .map(|(tonic, major)| format!("{camelot} {}", key_name(tonic, major)))
            })
            .unwrap_or_else(|| "-".to_string());

        let label_display = describe_labels(&hit.labels);

        // No score when the query only says what is unwanted.
        let score = result
            .score
            .map_or_else(|| "-".to_string(), |score| format!("{score:.4}"));

        // Only section search has a meaningful offset to report.
        let at = result
            .matched_offset_secs
            .map(format_offset)
            .unwrap_or_else(|| "-".to_string());

        // Blank where undefined (a single-chunk track has no pairwise
        // similarity to average).
        let homogeneity = hit
            .homogeneity
            .map(|h| format!("{h:.2}"))
            .unwrap_or_default();

        println!(
            "{:<5} {:<28} {:<22} {:>7} {:>7} {:>7} {:>7} {:<15} {:>7} {:>8} {:>7}",
            i + 1,
            title,
            artist,
            bpm_tag,
            bpm_computed,
            key_tag,
            key_computed,
            label_display,
            score,
            at,
            homogeneity
        );
    }

    // Grounded match explanations (9.5/9.6). The ranking itself is embedding
    // similarity; what follows is the track's measurable description, with
    // undefined features omitted rather than substituted.
    if explain {
        println!("\nMatch explanations (computed features; undefined values omitted):");
        for (i, hit) in hits.iter().enumerate() {
            let Some(features) = &hit.computed else {
                continue;
            };
            let title = hit
                .result
                .track
                .tags
                .title
                .as_deref()
                .unwrap_or("(unknown)")
                .chars()
                .take(26)
                .collect::<String>();
            println!("  {:<4} {:<28} {}", i + 1, title, explain_track(features));
        }
    }

    println!("\n{} results returned, ranked by {}.", hits.len(), order);
    println!(
        "Columns marked ~ (BPM, Key) are read from file tags; columns marked * are \
         computed from the audio. Tempo, Camelot, dynamics and pulse filters use \
         computed values across the whole library. Homog. is the mean pairwise \
         similarity between a track's chunks — blank where undefined."
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Fit, Provenance};

    #[test]
    fn a_partly_label_is_shown_as_partly() {
        let label = |name: &str, fit: u8| Label {
            name: name.into(),
            provenance: Provenance::Assigned,
            fit: Some(Fit::new(fit).unwrap()),
            reviewed: true,
        };

        let shown = describe_labels(&[label("FLOWING", 5), label("STILL", 3)]);

        assert_eq!(shown, "FLOWING, partly STILL");
    }
}

use anyhow::{Result, bail};

use crate::modeling::readiness::{ReadinessVerdict, Trend, suggest_candidates};
use crate::store::Store;

/// Run the readiness command: report every label's measured verdict, and —
/// when `label` is given — rank unlabeled candidates for it by embedding
/// similarity to its existing labeled examples.
///
/// The candidate path is deliberately independent of any trained model and of
/// the label's own readiness: it is the escape route the gate must never
/// block (design D5).
pub fn run(store: &Store, label: Option<&str>) -> Result<()> {
    if let Some(label) = label {
        return suggest(store, label);
    }

    let model = store.get_latest_model()?;
    match model {
        Some(model) => {
            let verdicts = store.load_readiness(model.id)?;
            if verdicts.is_empty() {
                println!(
                    "No readiness verdicts are stored for the latest model (id {}).\n\
                     Run 'curria train' to measure readiness.",
                    model.id
                );
            } else {
                print_report(&verdicts);
            }
        }
        None => {
            println!(
                "No trained model found, so no readiness verdicts have been measured.\n\
                 Use 'curria readiness --label <LABEL>' to suggest tracks to label next, or\n\
                 run 'curria train' first."
            );
        }
    }

    Ok(())
}

/// Print the per-label readiness report (task 9.3).
fn print_report(verdicts: &[ReadinessVerdict]) {
    println!("\nReadiness Report:");
    println!(
        "{:<16} {:>9} {:>9} {:>9} {:>10} {:>13} {:>10} {:>10}",
        "Label", "Examples", "Recall", "Precision", "Baseline", "Separability", "Threshold", "Verdict"
    );
    println!("{:-<96}", "");

    for v in verdicts {
        println!(
            "{:<16} {:>9} {:>8.1}% {:>8.1}% {:>9.1}% {:>13.2} {:>10.2} {:>10}",
            v.label,
            v.n_examples,
            v.recall * 100.0,
            v.precision * 100.0,
            v.prevalence_baseline * 100.0,
            v.separability.score(),
            v.threshold,
            if v.ready { "ready" } else { "NOT READY" }
        );
    }

    println!(
        "\nMeasured over {} labeled tracks. Prevalence and composition are stored with\n\
         each verdict, so a change in a label's accuracy that is really a change in its\n\
         prevalence is visible rather than mistaken for a change in model quality.",
        verdicts.first().map(|v| v.n_labeled).unwrap_or(0)
    );

    // The implication for any label that failed: is labeling more expected to
    // help, and at what count?
    let failed: Vec<&ReadinessVerdict> = verdicts.iter().filter(|v| !v.ready).collect();
    if failed.is_empty() {
        println!("\nEvery label has met the readiness bar.");
        return;
    }

    println!("\nLabels below the readiness bar:");
    for v in &failed {
        println!("\n  {}: failed {}", v.label, v.failed_criteria.join("; "));
        match v.trend {
            Trend::StillClimbing => match v.sufficient_count {
                Some(c) => println!(
                    "      More examples are expected to help: {} are needed (has {}).",
                    c, v.n_examples
                ),
                None => println!(
                    "      More examples are expected to help, but the bar was not reached at\n\
                     any measured count (has {}).",
                    v.n_examples
                ),
            },
            Trend::Plateaued => println!(
                "      More examples are not expected to help: the curve has plateaued, so the\n\
                 feature space — not the example count — is the limitation."
            ),
            Trend::Inconclusive => println!(
                "      The learning curve is inconclusive about whether more examples help."
            ),
        }
    }
}

/// Rank unlabeled candidates for a label by embedding similarity to its
/// existing labeled examples, and print them (tasks 9.1/9.2).
fn suggest(store: &Store, label: &str) -> Result<()> {
    // The label's labeled examples: manual ground truth only. A predicted
    // label is a guess, and a guess must never seed the centroid the user is
    // about to label against.
    let labeled_tracks = store.get_labeled_tracks()?;
    let mut labeled_embeddings: Vec<Vec<f32>> = Vec::new();
    for (track, labels) in &labeled_tracks {
        let has_label = labels.iter().any(|l| l.source == "manual" && l.label == label);
        if !has_label {
            continue;
        }
        if let Some(e) = store.get_embedding(track.id)? {
            labeled_embeddings.push(e);
        }
    }
    if labeled_embeddings.is_empty() {
        bail!(
            "No labeled examples of '{label}' have embeddings. Label some tracks (or run \
             'curria ingest' on them) first."
        );
    }

    let candidates_tracks = store.tracks_without_manual_label(label)?;
    let mut candidates: Vec<(i64, Vec<f32>)> = Vec::new();
    for track in &candidates_tracks {
        if let Some(e) = store.get_embedding(track.id)? {
            candidates.push((track.id, e));
        }
    }

    let ranked = suggest_candidates(&labeled_embeddings, &candidates, 20);

    if ranked.is_empty() {
        println!("No unlabeled candidates with embeddings found.");
        return Ok(());
    }

    println!(
        "\nSuggested tracks to label next for '{label}' ({} labeled examples, ranked by\n\
         embedding similarity):",
        labeled_embeddings.len()
    );
    println!("{:<8} {:<40} {:>10}", "Rank", "Title", "Similarity");
    println!("{:-<60}", "");
    for (rank, (track_id, similarity)) in ranked.iter().enumerate() {
        let title = candidates_tracks
            .iter()
            .find(|t| t.id == *track_id)
            .map(|t| t.title.as_deref().unwrap_or(&t.path))
            .unwrap_or("(unknown)");
        println!(
            "{:<8} {:<40} {:>10.3}",
            rank + 1,
            title.chars().take(38).collect::<String>(),
            similarity
        );
    }

    println!(
        "\nThese are candidates to consider, not predictions: the readiness gate restricts\n\
         what is published as a prediction, never what you can be shown to label next."
    );

    Ok(())
}

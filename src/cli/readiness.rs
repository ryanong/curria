use anyhow::Result;

use crate::library::Library;
use crate::modeling::assess_readiness::ReadinessAssessment;
use crate::modeling::readiness::{ReadinessVerdict, Trend};

/// Report every label's measured verdict, or — when `label` is given — rank
/// candidates to label next for it.
pub fn run(library: &Library, label: Option<&str>) -> Result<()> {
    if let Some(label) = label {
        return suggest(library, label);
    }

    match library.assess_readiness().run()? {
        ReadinessAssessment::Measured { verdicts, changed_since_training } => {
            print_report(&verdicts);
            print_changed_since_training(&changed_since_training);
        }
        ReadinessAssessment::Unmeasured { model_id } => println!(
            "No readiness verdicts are stored for the latest model (id {}).\n\
             Run 'curria train' to measure readiness.",
            model_id
        ),
        ReadinessAssessment::NoModel => println!(
            "No trained model found, so no readiness verdicts have been measured.\n\
             Use 'curria readiness --label <LABEL>' to suggest tracks to label next, or\n\
             run 'curria train' first."
        ),
    }
    Ok(())
}

fn print_changed_since_training(labels: &[String]) {
    if labels.is_empty() {
        return;
    }
    println!(
        "\nExamples changed since the model was trained: {}.\n\
         Run 'curria train' so readiness reflects them.",
        labels.join(", ")
    );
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

/// Print the ranked candidates for a label.
fn suggest(library: &Library, label: &str) -> Result<()> {
    let suggestions = library.suggest_candidates().run(label)?;
    if suggestions.candidates.is_empty() {
        println!("No unlabeled candidates with embeddings found.");
        return Ok(());
    }

    println!(
        "\nSuggested tracks to label next for '{label}' ({} labeled examples, ranked by\n\
         embedding similarity):",
        suggestions.labeled_examples
    );
    println!("{:<8} {:<40} {:>10}", "Rank", "Title", "Similarity");
    println!("{:-<60}", "");
    let catalog = library.catalog();
    for (rank, (track_id, similarity)) in suggestions.candidates.iter().enumerate() {
        let title = catalog
            .track(*track_id)?
            .map(|t| t.display_title().to_string())
            .unwrap_or_else(|| "(unknown)".to_string());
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

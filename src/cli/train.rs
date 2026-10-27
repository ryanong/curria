use anyhow::Result;
use std::path::PathBuf;

use crate::catalog::training_labels::TrainingLabels;
use crate::cli::presenters::print_eval_report;
use crate::cli::progress::TerminalProgress;
use crate::embedding;
use crate::embedding::encoder::EMBEDDING_DIM;
use crate::library::Library;
use crate::modeling::readiness::{ReadinessReport, Trend};
use crate::modeling::train_model::{TrainOptions, TrainOutcome};

pub fn run(
    library: &Library,
    labels_csv: Option<PathBuf>,
    label_dir: Option<PathBuf>,
    epochs: usize,
    learning_rate: f64,
    zero_shot_baseline: bool,
    as_of: Option<String>,
) -> Result<()> {
    let labels = match (labels_csv, label_dir) {
        (Some(csv), _) => TrainingLabels::Csv(csv),
        (None, Some(dir)) => TrainingLabels::Folders(dir),
        (None, None) => TrainingLabels::Stored,
    };
    let options = TrainOptions {
        labels,
        epochs,
        learning_rate,
        zero_shot_baseline,
        as_of,
    };

    let outcome = library.train().run(&options, &TerminalProgress::messages())?;
    present(&outcome);
    Ok(())
}

fn present(outcome: &TrainOutcome) {
    if let Some(accuracies) = &outcome.zero_shot {
        print_zero_shot(&outcome.label_names, accuracies);
    }

    if let Some(report) = &outcome.readiness {
        print_eval_report(&report.report, "Held-out evaluation (audio-only features):");
        println!(
            "\n  Note: this is a held-out number, not the in-sample training\n  \
             accuracy reported below. A lower value than a previous\n  \
             in-sample figure is not a regression — it is the first\n  \
             measurement that excludes provenance shortcuts."
        );
    }

    println!("\nTraining Summary:");
    println!("{:<20} {:>10} {:>12}", "Label", "Examples", "Accuracy");
    println!("{:-<44}", "");
    for (i, name) in outcome.label_names.iter().enumerate() {
        let count = outcome.label_counts.get(i).unwrap_or(&0);
        let acc = outcome.in_sample_accuracy.get(i).unwrap_or(&0.0);
        println!("{:<20} {:>10} {:>11.1}%", name, count, acc * 100.0);
    }
    println!(
        "\nNote: the accuracies above are in-sample (measured on the training\n\
         data itself). Use the held-out evaluation for real performance."
    );

    if let Some(report) = &outcome.readiness {
        print_thresholds(report);
        print_readiness_implications(report);
    }

    println!(
        "\nModel saved to database (analyzer version {}, \
         {} embedding + {} computed feature dimensions over {} tracks with analysis).",
        embedding::VERSION,
        EMBEDDING_DIM,
        outcome.computed_dims,
        outcome.standardizer_fit_n,
    );
}

fn print_zero_shot(label_names: &[String], accuracies: &[f64]) {
    println!("\nZero-Shot Baseline:");
    println!("{:<20} {:>12}", "Label", "Accuracy");
    println!("{:-<34}", "");
    for (name, acc) in label_names.iter().zip(accuracies) {
        println!("{:<20} {:>11.1}%", name, acc * 100.0);
    }
}

/// Per-label calibrated thresholds and the performance each achieves at its
/// own threshold, with the measured verdict.
fn print_thresholds(report: &ReadinessReport) {
    println!("\nCalibrated thresholds:");
    println!(
        "{:<20} {:>10} {:>10} {:>10} {:>10}",
        "Label", "Threshold", "Recall", "Precision", "Verdict"
    );
    println!("{:-<62}", "");
    for v in &report.verdicts {
        println!(
            "{:<20} {:>10.2} {:>9.1}% {:>9.1}% {:>10}",
            v.label,
            v.threshold,
            v.recall * 100.0,
            v.precision * 100.0,
            if v.ready { "ready" } else { "NOT READY" }
        );
    }
}

/// For each label, what the learning curve implies about labeling more.
fn print_readiness_implications(report: &ReadinessReport) {
    for v in &report.verdicts {
        if v.ready {
            if let Some(c) = v.sufficient_count {
                eprintln!(
                    "Note: label '{}' met the readiness bar at {} examples (has {}).",
                    v.label, c, v.n_examples
                );
            }
            continue;
        }
        match v.trend {
            Trend::StillClimbing => match v.sufficient_count {
                Some(c) => eprintln!(
                    "Warning: label '{}' has {} examples but needs {} to be ready; \
                     more examples are expected to help.",
                    v.label, v.n_examples, c
                ),
                None => eprintln!(
                    "Warning: label '{}' has {} examples and has not reached the \
                     readiness bar at any measured count; more examples are expected to help.",
                    v.label, v.n_examples
                ),
            },
            Trend::Plateaued => eprintln!(
                "Warning: label '{}' has {} examples and has plateaued below the \
                 readiness bar; more examples are not expected to help — the feature \
                 space is the limitation.",
                v.label, v.n_examples
            ),
            Trend::Inconclusive => eprintln!(
                "Warning: label '{}' has {} examples and the learning curve is \
                 inconclusive about whether more examples help.",
                v.label, v.n_examples
            ),
        }
    }
}

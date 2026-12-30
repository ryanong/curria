//! Measure each computed-feature group's contribution to held-out accuracy
//! (task group 8).
//!
//! Features enter the classifier one group at a time so a change in accuracy
//! can be attributed to one of them (D8). For each incremental prefix of
//! [`FeatureGroup`] — embedding alone, then + tempo, + articulation, +
//! dynamics, + key, + spectral, + stillness — this trains a linear head on a
//! deterministic split and reports:
//!
//!   * overall held-out top-1 accuracy,
//!   * the same number restricted to the in-scope labels (everything except
//!     LYRICAL, which the proposal excludes as a non-goal),
//!   * the format and duration gaps that expose provenance or duration
//!     shortcuts.
//!
//! Several split seeds are run so a few percentage points of difference is not
//! mistaken for a real effect: on a held-out set of ~180 tracks, split luck
//! moves the number more than most of these groups will.
//!
//! ```text
//! cargo run --release --example feature_integration -- --db <db>
//! ```
//!
//! `--compare-tagging` instead measures what the tagging embedding adds to the
//! matching one: both are trained with the production settings on the same [`COMPARISON_SPLITS`] splits, and
//! every label's recall and precision are reported side by side. With
//! `--against OTHER.db` the other side is that library's embeddings, which must
//! hold the same songs and ratings.

use anyhow::{Context, Result};
use candle_core::Device;
use std::path::PathBuf;

use curria::Library;
use curria::NoProgress;
use curria::lab::StderrProgress;
use curria::lab::eval_report::print_eval_report;
use curria::lab::repository::LabRepository;
use curria::modeling::classifier;
use curria::modeling::evaluation::{
    self, EvalReport, EvalSample, Evaluation, SPLIT_SEED, TrainingSettings,
};
use curria::modeling::featurization::{
    EMBEDDING_BLOCK_DIM, FeatureGroup, RETAINED_GROUPS, columns_of,
};
use curria::modeling::readiness::calibrate_thresholds;
use curria::modeling::train_model;

/// Training length and step size. The production defaults (100 epochs at
/// 0.001) barely move a 512-dim linear layer on this library; these are large
/// enough for the model to actually fit, which is what makes the comparison
/// between groups meaningful.
const DEFAULT_EPOCHS: usize = 2000;
const DEFAULT_LEARNING_RATE: f64 = 0.01;

/// Weight decay applied to the linear head (task 8.8).
const DEFAULT_WEIGHT_DECAY: f64 = 0.01;

/// Split seeds over which the headline number is averaged.
const DEFAULT_SEEDS: usize = 5;

/// Paired splits [`compare_tagging`] averages over.
const COMPARISON_SPLITS: u64 = 31;

struct Config {
    db: PathBuf,
    epochs: usize,
    learning_rate: f64,
    weight_decay: f64,
    seeds: usize,
    holdout: bool,
}

impl Config {
    fn training(&self) -> TrainingSettings {
        TrainingSettings {
            epochs: self.epochs,
            learning_rate: self.learning_rate,
            weight_decay: self.weight_decay,
        }
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let db = args
        .iter()
        .position(|a| a == "--db")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from)
        .context("usage: --db <path to library.db> [--epochs N] [--lr X] [--weight-decay X] [--seeds N] [--holdout]")?;

    let flag = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let config = Config {
        db,
        epochs: flag("--epochs")
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(DEFAULT_EPOCHS),
        learning_rate: flag("--lr")
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(DEFAULT_LEARNING_RATE),
        weight_decay: flag("--weight-decay")
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(DEFAULT_WEIGHT_DECAY),
        seeds: flag("--seeds")
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(DEFAULT_SEEDS),
        holdout: args.iter().any(|a| a == "--holdout"),
    };

    let library = Library::open_with(&config.db, Default::default())?;

    let (samples, paths, label_names) = load_samples(&library)?;
    if samples.is_empty() {
        anyhow::bail!(
            "no labeled tracks with embeddings found in {}",
            config.db.display()
        );
    }
    let num_labels = label_names.len();

    if args.iter().any(|a| a == "--compare-tagging") {
        return compare_tagging(&samples, &label_names);
    }
    if let Some(other) = flag("--against") {
        let (others, _, _) = load_samples(&Library::open_with(
            &PathBuf::from(other),
            Default::default(),
        )?)?;
        anyhow::ensure!(others.len() == samples.len(), "not the same songs");
        return compare(&others, &samples, &label_names);
    }

    // The final-accuracy report (task 10.3) must be measured on the same split
    // as the reference baseline — the stored `holdout` table — so it is
    // comparable to the 80.2% figure rather than to a freshly hashed split.
    if config.holdout {
        let holdout_paths = LabRepository::new(library.db().conn()).holdout_paths()?;
        return run_holdout_comparison(&samples, &paths, &label_names, &config, &holdout_paths);
    }

    // LYRICAL is out of scope for the success criteria (proposal non-goals,
    // task 8.10): it is measured only as part of the overall number, and the
    // in-scope metric below excludes it.
    let in_scope: Vec<usize> = (0..num_labels)
        .filter(|i| label_names[*i] != "LYRICAL")
        .collect();

    println!(
        "Loaded {} labeled tracks ({} labels: {:?})",
        samples.len(),
        num_labels,
        label_names
    );
    println!(
        "Training: {} epochs at lr {}, weight decay {}, averaged over {} split seeds",
        config.epochs, config.learning_rate, config.weight_decay, config.seeds
    );

    let device = Device::Cpu;
    let seeds: Vec<u64> = (0..config.seeds).map(|i| SPLIT_SEED + i as u64).collect();

    // The integration ladder: embedding only, then one group at a time.
    let ladder: Vec<(&str, Vec<FeatureGroup>)> = vec![
        ("embeddings only", vec![]),
        ("+ tempo", vec![FeatureGroup::Tempo]),
        (
            "+ articulation",
            vec![FeatureGroup::Tempo, FeatureGroup::Articulation],
        ),
        (
            "+ dynamics",
            vec![
                FeatureGroup::Tempo,
                FeatureGroup::Articulation,
                FeatureGroup::Dynamics,
            ],
        ),
        (
            "+ key",
            vec![
                FeatureGroup::Tempo,
                FeatureGroup::Articulation,
                FeatureGroup::Dynamics,
                FeatureGroup::Key,
            ],
        ),
        (
            "+ spectral",
            vec![
                FeatureGroup::Tempo,
                FeatureGroup::Articulation,
                FeatureGroup::Dynamics,
                FeatureGroup::Key,
                FeatureGroup::Spectral,
            ],
        ),
        ("+ stillness (all)", FeatureGroup::ALL.to_vec()),
    ];

    println!(
        "\n{:<22} {:>5} {:>9} {:>9} {:>9} {:>13} {:>10} {:>13} {:>13}",
        "feature set",
        "dim",
        "in-samp",
        "overall",
        "in-scope",
        "format gap",
        "dur gap",
        "Δ overall",
        "gap"
    );
    println!(
        "{:-<22} {:-<5} {:-<9} {:-<9} {:-<9} {:-<13} {:-<10} {:-<13} {:-<13}",
        "", "", "", "", "", "", "", "", ""
    );

    let mut rows = Vec::new();
    for (name, groups) in &ladder {
        let dim = EMBEDDING_BLOCK_DIM + columns_of(groups).len();
        let averages = average_over_seeds(
            &samples,
            &label_names,
            groups,
            &in_scope,
            &seeds,
            &device,
            &config,
        )?;
        rows.push((name, dim, averages));
    }

    let baseline_overall = rows[0].2.overall;
    for (name, dim, averages) in &rows {
        println!(
            "{:<22} {:>5} {:>8.1}% {:>8.1}% {:>8.1}% {:>13} {:>10} {:>+12.1} pp {:>12.1} pp",
            name,
            dim,
            averages.in_sample * 100.0,
            averages.overall * 100.0,
            averages.in_scope * 100.0,
            averages
                .format_gap
                .map(|g| format!("{:.1} pp", g * 100.0))
                .unwrap_or_else(|| "n/a".into()),
            averages
                .duration_gap
                .map(|g| format!("{:.1} pp", g * 100.0))
                .unwrap_or_else(|| "n/a".into()),
            (averages.overall - baseline_overall) * 100.0,
            (averages.in_sample - averages.overall) * 100.0,
        );
    }

    // The detailed stratification for the two ends of the ladder, so the
    // headline numbers are not read without their format/duration breakdown.
    println!("\nThe two ends of the ladder, on the primary split seed:");
    let primary = seeds[0];
    for (name, groups) in [&ladder[0], &ladder[ladder.len() - 1]] {
        let Evaluation {
            report,
            predictions: probs,
            held_out: test,
        } = evaluation::train_and_evaluate_detailed(
            &samples,
            &label_names,
            groups,
            config.training(),
            &device,
            primary,
            &StderrProgress,
        )?;
        print_eval_report(&report, &format!("{name} (seed {primary})"));
        let in_scope_acc = in_scope_top1(&probs, &test, &in_scope);
        println!(
            "  in-scope held-out top-1 (excluding LYRICAL): {:>6.1}%",
            in_scope_acc * 100.0
        );
    }

    println!("\nHow to read this:");
    println!(
        "  A group is retained when it raises in-scope held-out accuracy over the\n\
         previous rung. The Δ column is against embedding-only, not the previous\n\
         rung, so a group that adds nothing but is carried by tempo still shows as\n\
         an overall gain; the task asks for the per-group attribution, which the\n\
         rungs above make visible."
    );

    Ok(())
}

/// One label's held-out scores on every split. Recall and precision are at the
/// 0.5 threshold; average precision does not depend on a threshold.
#[derive(Default)]
struct LabelScores {
    recall: Vec<f64>,
    precision: Vec<f64>,
    average_precision: Vec<f64>,
    /// At a cut-off calibrated on the other half of the held-out tracks.
    calibrated_recall: Vec<f64>,
    calibrated_precision: Vec<f64>,
}

/// Matching + tempo against matching + tagging + tempo, on identical splits.
fn compare_tagging(samples: &[EvalSample], label_names: &[String]) -> Result<()> {
    let without_tagging: Vec<EvalSample> = samples
        .iter()
        .map(|s| EvalSample {
            tagging: Vec::new(),
            ..s.clone()
        })
        .collect();

    compare(&without_tagging, samples, label_names)
}

/// Two inputs for the same songs, trained and scored on identical splits.
fn compare(before: &[EvalSample], after: &[EvalSample], label_names: &[String]) -> Result<()> {
    println!("{} tracks, {COMPARISON_SPLITS} paired splits", after.len());
    let (scored_before, scored_after) = std::thread::scope(|scope| {
        let first = scope.spawn(|| score_over_splits(before, label_names));
        let second = score_over_splits(after, label_names);
        (first.join().expect("scoring panicked"), second)
    });
    let (before, before_top1) = scored_before?;
    let (after, after_top1) = scored_after?;
    println!(
        "Overall top-1: {:.1}% -> {:.1}%",
        mean(&before_top1) * 100.0,
        mean(&after_top1) * 100.0
    );
    for (i, label) in label_names.iter().enumerate() {
        print_paired(label, "recall", &before[i].recall, &after[i].recall);
        print_paired(
            label,
            "precision",
            &before[i].precision,
            &after[i].precision,
        );
        print_paired(
            label,
            "avg prec",
            &before[i].average_precision,
            &after[i].average_precision,
        );
        print_paired(
            label,
            "cal recall",
            &before[i].calibrated_recall,
            &after[i].calibrated_recall,
        );
        print_paired(
            label,
            "cal prec",
            &before[i].calibrated_precision,
            &after[i].calibrated_precision,
        );
    }
    Ok(())
}

/// Per-label scores and overall top-1 accuracy, one entry per split.
fn score_over_splits(
    samples: &[EvalSample],
    label_names: &[String],
) -> Result<(Vec<LabelScores>, Vec<f64>)> {
    let mut labels: Vec<LabelScores> = label_names.iter().map(|_| LabelScores::default()).collect();
    let mut top1 = Vec::new();
    let settings = TrainingSettings {
        epochs: train_model::DEFAULT_EPOCHS,
        learning_rate: train_model::DEFAULT_LEARNING_RATE,
        weight_decay: classifier::DEFAULT_WEIGHT_DECAY,
    };
    for split in 0..COMPARISON_SPLITS {
        let Evaluation {
            report,
            predictions: probs,
            held_out: test,
        } = evaluation::train_and_evaluate_detailed(
            samples,
            label_names,
            RETAINED_GROUPS,
            settings,
            &Device::Cpu,
            SPLIT_SEED + split,
            &NoProgress,
        )?;
        top1.push(report.overall);
        for (i, (scores, metrics)) in labels.iter_mut().zip(&report.per_label).enumerate() {
            scores.recall.push(metrics.recall);
            scores.precision.push(metrics.precision);
            scores
                .average_precision
                .push(average_precision(&probs, &test, i));
            let (recall, precision) = calibrated_scores(&probs, &test, i);
            scores.calibrated_recall.push(recall);
            scores.calibrated_precision.push(precision);
        }
    }
    Ok((labels, top1))
}

/// Mean precision at the rank of each track that carries `label`, over the
/// held-out tracks ranked by their score for it.
fn average_precision(probs: &[Vec<f32>], test: &[&EvalSample], label: usize) -> f64 {
    let mut ranked: Vec<(f32, bool)> = probs
        .iter()
        .zip(test)
        .map(|(row, sample)| (row[label], sample.is_positive(label)))
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0));

    let precisions: Vec<f64> = ranked
        .iter()
        .enumerate()
        .filter(|(_, (_, carries_label))| *carries_label)
        .enumerate()
        .map(|(found, (rank, _))| (found + 1) as f64 / (rank + 1) as f64)
        .collect();
    mean(&precisions)
}

/// Recall and precision for `label` with its cut-off calibrated the way
/// training does, but never on the tracks it is scored on: each half of the
/// held-out set is scored at the cut-off the other half chose.
fn calibrated_scores(probs: &[Vec<f32>], test: &[&EvalSample], label: usize) -> (f64, f64) {
    let half = |parity: usize| -> (Vec<Vec<f32>>, Vec<&EvalSample>) {
        let indices = (0..test.len()).filter(|i| i % 2 == parity);
        indices.map(|i| (probs[i].clone(), test[i])).unzip()
    };
    let halves = [half(0), half(1)];

    let (mut hits, mut predicted, mut carrying) = (0usize, 0usize, 0usize);
    for (scored, calibrating) in [(&halves[0], &halves[1]), (&halves[1], &halves[0])] {
        let cut_offs = calibrate_thresholds(&calibrating.0, &calibrating.1, probs[0].len());
        for (row, sample) in scored.0.iter().zip(&scored.1) {
            let fires = f64::from(row[label]) >= cut_offs[label];
            let carries = sample.is_positive(label);
            hits += usize::from(fires && carries);
            predicted += usize::from(fires);
            carrying += usize::from(carries);
        }
    }
    (
        hits as f64 / carrying.max(1) as f64,
        hits as f64 / predicted.max(1) as f64,
    )
}

/// Both means, their difference in points, and on how many splits it rose.
fn print_paired(label: &str, metric: &str, before: &[f64], after: &[f64]) {
    let changes: Vec<f64> = after.iter().zip(before).map(|(a, b)| a - b).collect();
    println!(
        "{label:<10} {metric:<10} {:>5.1}% -> {:>5.1}%  {:>+6.2} pp  (higher on {} of {})",
        mean(before) * 100.0,
        mean(after) * 100.0,
        mean(&changes) * 100.0,
        changes.iter().filter(|c| **c > 0.0).count(),
        changes.len(),
    );
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// Each metric averaged over the split seeds.
struct Averages {
    in_sample: f64,
    overall: f64,
    in_scope: f64,
    format_gap: Option<f64>,
    duration_gap: Option<f64>,
}

/// Mean of each metric over the requested split seeds.
fn average_over_seeds(
    samples: &[EvalSample],
    label_names: &[String],
    groups: &[FeatureGroup],
    in_scope: &[usize],
    seeds: &[u64],
    device: &Device,
    config: &Config,
) -> Result<Averages> {
    let mut in_sample = 0.0;
    let mut overall = 0.0;
    let mut in_scope_acc = 0.0;
    let mut format_gaps: Vec<f64> = Vec::new();
    let mut duration_gaps: Vec<f64> = Vec::new();

    for seed in seeds {
        let Evaluation {
            report,
            predictions: probs,
            held_out: test,
        } = evaluation::train_and_evaluate_detailed(
            samples,
            label_names,
            groups,
            config.training(),
            device,
            *seed,
            &StderrProgress,
        )?;
        in_sample += report.in_sample;
        overall += report.overall;
        in_scope_acc += in_scope_top1(&probs, &test, in_scope);
        if let Some(gap) = EvalReport::max_gap(&report.by_format, 10) {
            format_gaps.push(gap);
        }
        if let Some(gap) = EvalReport::max_gap(&report.by_duration, 10) {
            duration_gaps.push(gap);
        }
    }

    let n = seeds.len() as f64;
    let mean = |v: &[f64]| {
        if v.is_empty() {
            None
        } else {
            Some(v.iter().sum::<f64>() / v.len() as f64)
        }
    };
    Ok(Averages {
        in_sample: in_sample / n,
        overall: overall / n,
        in_scope: in_scope_acc / n,
        format_gap: mean(&format_gaps),
        duration_gap: mean(&duration_gaps),
    })
}

/// Top-1 accuracy over samples that have at least one in-scope true label,
/// requiring the top prediction to be one of those in-scope labels.
///
/// A LYRICAL-only sample is excluded: judging it would make the out-of-scope
/// label part of the success criterion. A non-LYRICAL sample whose top
/// prediction is LYRICAL counts as wrong.
fn in_scope_top1(probs: &[Vec<f32>], samples: &[&EvalSample], in_scope: &[usize]) -> f64 {
    let mut n = 0usize;
    let mut correct = 0usize;
    for (row, sample) in probs.iter().zip(samples.iter()) {
        let has_in_scope = in_scope.iter().any(|&label| sample.is_positive(label));
        if !has_in_scope {
            continue;
        }
        n += 1;
        let best = row
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i)
            .unwrap_or(0);
        if in_scope.contains(&best) && sample.is_positive(best) {
            correct += 1;
        }
    }
    if n == 0 {
        return 0.0;
    }
    correct as f64 / n as f64
}

/// Evaluate the final post-change feature set on the stored `holdout` split
/// (task 10.3), so the number is comparable to the reference baseline rather
/// than to a freshly hashed partition.
fn run_holdout_comparison(
    samples: &[EvalSample],
    paths: &[String],
    label_names: &[String],
    config: &Config,
    holdout_paths: &[String],
) -> Result<()> {
    let num_labels = label_names.len();
    let holdout: std::collections::HashSet<&str> =
        holdout_paths.iter().map(|s| s.as_str()).collect();

    let mut train: Vec<&EvalSample> = Vec::new();
    let mut test: Vec<&EvalSample> = Vec::new();
    for (sample, path) in samples.iter().zip(paths.iter()) {
        if holdout.contains(path.as_str()) {
            test.push(sample);
        } else {
            train.push(sample);
        }
    }

    // Fall back to the deterministic split when the database records no holdout
    // table (e.g. a fresh library with no prior change run).
    if test.is_empty() || train.is_empty() {
        let (t, e) = evaluation::deterministic_split(
            samples,
            evaluation::HOLDOUT_FRACTION,
            evaluation::SPLIT_SEED,
        );
        train = t;
        test = e;
    }

    let in_scope: Vec<usize> = (0..num_labels)
        .filter(|i| label_names[*i] != "LYRICAL")
        .collect();

    println!(
        "Final-accuracy report (task 10.3): {} train / {} held out{}",
        train.len(),
        test.len(),
        if holdout.is_empty() {
            " (deterministic 80/20 fallback)"
        } else {
            " (from the stored `holdout` table)"
        }
    );

    let device = Device::Cpu;
    // The post-change feature set is the retained groups only (D20): tempo
    // cleared the bar and the other five were dropped. Measuring ALL here
    // would report a feature set the shipped classifier never uses.
    let groups = RETAINED_GROUPS;
    let Evaluation {
        report,
        predictions: probs,
        held_out: test_samples,
    } = evaluation::train_and_evaluate_split(
        &train,
        &test,
        label_names,
        groups,
        config.training(),
        &device,
        &StderrProgress,
    )?;
    print_eval_report(
        &report,
        "Retained computed feature groups (the post-change feature set)",
    );
    let in_scope_acc = in_scope_top1(&probs, &test_samples, &in_scope);
    println!(
        "  in-scope held-out top-1 (excluding LYRICAL): {:>6.1}%",
        in_scope_acc * 100.0
    );

    Ok(())
}

/// Load labeled samples through the production repositories, in stable path
/// order so the split is reproducible across runs.
fn load_samples(library: &Library) -> Result<(Vec<EvalSample>, Vec<String>, Vec<String>)> {
    let mut labeled = library
        .labels()
        .training_set(None)?
        .into_iter()
        .filter(|(_, examples)| !examples.positives.is_empty())
        .collect::<Vec<_>>();
    // Stable order so training is reproducible across runs.
    labeled.sort_by(|a, b| a.0.path.cmp(&b.0.path));

    let mut label_names: Vec<String> = labeled
        .iter()
        .flat_map(|(_, examples)| examples.positives.iter().cloned())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    label_names.sort();

    let mut samples: Vec<EvalSample> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    let mut missing_embeddings = 0;
    let mut missing_features = 0;

    let mut songs = library.catalog().song_keys()?;
    for (track, examples) in &labeled {
        let matching = library.embeddings().mean_embedding(track.id)?;
        let tagging = library.embeddings().mean_tagging(track.id)?;
        let (Some(matching), Some(tagging)) = (matching, tagging) else {
            missing_embeddings += 1;
            continue;
        };
        let computed = library.features().get(track.id)?;
        if computed.is_none() {
            missing_features += 1;
        }

        samples.push(EvalSample {
            song: songs
                .remove(&track.id)
                .context("labeled track is not in the catalog")?,
            matching,
            tagging,
            computed,
            roles: label_names
                .iter()
                .map(|name| examples.role_for(name))
                .collect(),
            format: evaluation::format_of_path(&track.path),
            duration_secs: track.duration_secs,
        });
        paths.push(track.path.clone());
    }

    if missing_embeddings > 0 {
        eprintln!("Skipped {missing_embeddings} labeled tracks that have not been listened to.");
    }
    if missing_features > 0 {
        eprintln!(
            "Warning: {missing_features} labeled tracks have no computed features and will \
             train on their embeddings alone."
        );
    }

    Ok((samples, paths, label_names))
}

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

use anyhow::{Context, Result};
use candle_core::Device;
use std::path::PathBuf;

use curria::embedding::encoder::EMBEDDING_DIM;
use curria::modeling::evaluation::{self, EvalReport, EvalSample, SPLIT_SEED};
use curria::modeling::featurization::{FeatureGroup, RETAINED_GROUPS, columns_of};
use curria::Library;
use curria::cli::presenters::print_eval_report;
use curria::lab::StderrProgress;
use curria::lab::repository::LabRepository;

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

struct Config {
    db: PathBuf,
    epochs: usize,
    learning_rate: f64,
    weight_decay: f64,
    seeds: usize,
    holdout: bool,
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
        anyhow::bail!("no labeled tracks with embeddings found in {}", config.db.display());
    }
    let num_labels = label_names.len();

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

    println!("Loaded {} labeled tracks ({} labels: {:?})", samples.len(), num_labels, label_names);
    println!(
        "Training: {} epochs at lr {}, weight decay {}, averaged over {} split seeds",
        config.epochs, config.learning_rate, config.weight_decay, config.seeds
    );

    let device = Device::Cpu;
    let seeds: Vec<u64> = (0..config.seeds).map(|i| SPLIT_SEED + i as u64).collect();

    // The integration ladder: embedding only, then one group at a time.
    let ladder: Vec<(&str, Vec<FeatureGroup>)> = vec![
        ("embedding only", vec![]),
        ("+ tempo", vec![FeatureGroup::Tempo]),
        (
            "+ articulation",
            vec![FeatureGroup::Tempo, FeatureGroup::Articulation],
        ),
        (
            "+ dynamics",
            vec![FeatureGroup::Tempo, FeatureGroup::Articulation, FeatureGroup::Dynamics],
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
        (
            "+ stillness (all)",
            FeatureGroup::ALL.to_vec(),
        ),
    ];

    println!("\n{:<22} {:>5} {:>9} {:>9} {:>9} {:>13} {:>10} {:>13} {:>13}", "feature set", "dim", "in-samp", "overall", "in-scope", "format gap", "dur gap", "Δ overall", "gap");
    println!("{:-<22} {:-<5} {:-<9} {:-<9} {:-<9} {:-<13} {:-<10} {:-<13} {:-<13}", "", "", "", "", "", "", "", "", "");

    let mut rows: Vec<(String, usize, f64, f64, f64, Option<f64>, Option<f64>)> = Vec::new();
    for (name, groups) in &ladder {
        let dim = EMBEDDING_DIM + columns_of(groups).len();
        let (in_sample, overall, in_scope_acc, format_gap, duration_gap) =
            average_over_seeds(
                &samples,
                num_labels,
                &label_names,
                groups,
                &in_scope,
                &seeds,
                &device,
                &config,
            )?;
        rows.push((name.to_string(), dim, in_sample, overall, in_scope_acc, format_gap, duration_gap));
    }

    let baseline_overall = rows[0].3;
    for (name, dim, in_sample, overall, in_scope_acc, format_gap, duration_gap) in &rows {
        println!(
            "{:<22} {:>5} {:>8.1}% {:>8.1}% {:>8.1}% {:>13} {:>10} {:>+12.1} pp {:>12.1} pp",
            name,
            dim,
            in_sample * 100.0,
            overall * 100.0,
            in_scope_acc * 100.0,
            format_gap
                .map(|g| format!("{:.1} pp", g * 100.0))
                .unwrap_or_else(|| "n/a".into()),
            duration_gap
                .map(|g| format!("{:.1} pp", g * 100.0))
                .unwrap_or_else(|| "n/a".into()),
            (overall - baseline_overall) * 100.0,
            (in_sample - overall) * 100.0,
        );
    }

    // The detailed stratification for the two ends of the ladder, so the
    // headline numbers are not read without their format/duration breakdown.
    println!("\nThe two ends of the ladder, on the primary split seed:");
    let primary = seeds[0];
    for (name, groups) in [&ladder[0], &ladder[ladder.len() - 1]] {
        let (report, probs, test) = evaluation::train_and_evaluate_detailed(
            &samples,
            num_labels,
            &label_names,
            groups,
            config.epochs,
            config.learning_rate,
            &device,
            primary,
            config.weight_decay,
            &StderrProgress,
        )?;
        print_eval_report(&report, &format!("{name} (seed {primary})"));
        let in_scope_acc = in_scope_top1(&probs, &test, &in_scope);
        println!("  in-scope held-out top-1 (excluding LYRICAL): {:>6.1}%", in_scope_acc * 100.0);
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

/// Mean of each metric over the requested split seeds.
#[allow(clippy::too_many_arguments)]
fn average_over_seeds(
    samples: &[EvalSample],
    num_labels: usize,
    label_names: &[String],
    groups: &[FeatureGroup],
    in_scope: &[usize],
    seeds: &[u64],
    device: &Device,
    config: &Config,
) -> Result<(f64, f64, f64, Option<f64>, Option<f64>)> {
    let mut in_sample = 0.0;
    let mut overall = 0.0;
    let mut in_scope_acc = 0.0;
    let mut format_gaps: Vec<f64> = Vec::new();
    let mut duration_gaps: Vec<f64> = Vec::new();

    for seed in seeds {
        let (report, probs, test) = evaluation::train_and_evaluate_detailed(
            samples,
            num_labels,
            label_names,
            groups,
            config.epochs,
            config.learning_rate,
            device,
            *seed,
            config.weight_decay,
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
    Ok((
        in_sample / n,
        overall / n,
        in_scope_acc / n,
        mean(&format_gaps),
        mean(&duration_gaps),
    ))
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
        let has_in_scope = sample
            .labels
            .iter()
            .enumerate()
            .any(|(i, v)| *v >= 0.5 && in_scope.contains(&i));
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
        if in_scope.contains(&best) && sample.labels.get(best).copied().unwrap_or(0.0) >= 0.5 {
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
    let holdout: std::collections::HashSet<&str> = holdout_paths.iter().map(|s| s.as_str()).collect();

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
        let (t, e) = evaluation::deterministic_split(samples, evaluation::HOLDOUT_FRACTION, evaluation::SPLIT_SEED);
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
    let (report, probs, test_samples) = evaluation::train_and_evaluate_split(
        &train,
        &test,
        num_labels,
        label_names,
        groups,
        config.epochs,
        config.learning_rate,
        config.weight_decay,
        &device,
        &StderrProgress,
    )?;
    print_eval_report(&report, "Retained computed feature groups (the post-change feature set)");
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
        .catalog()
        .training_set(None)?
        .into_iter()
        .filter(|(_, examples)| !examples.positives.is_empty())
        .map(|(source, examples)| (source, examples.positives))
        .collect::<Vec<_>>();
    // Stable order so the index-based split is reproducible across runs.
    labeled.sort_by(|a, b| a.0.path.cmp(&b.0.path));

    let mut label_names: Vec<String> = labeled
        .iter()
        .flat_map(|(_, labels)| labels.iter().cloned())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    label_names.sort();

    let mut samples: Vec<EvalSample> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    let mut missing_embeddings = 0;
    let mut missing_features = 0;

    for (track, labels) in &labeled {
        let embedding = match library.embeddings().mean_embedding(track.id)? {
            Some(e) => e,
            None => {
                missing_embeddings += 1;
                continue;
            }
        };
        let computed = library.features().get(track.id)?;
        if computed.is_none() {
            missing_features += 1;
        }

        let mut multi_hot = vec![0.0f32; label_names.len()];
        for label in labels {
            if let Some(i) = label_names.iter().position(|n| n == label) {
                multi_hot[i] = 1.0;
            }
        }

        samples.push(EvalSample {
            embedding,
            computed,
            labels: multi_hot,
            format: evaluation::format_of_path(&track.path),
            duration_secs: track.duration_secs,
        });
        paths.push(track.path.clone());
    }

    if missing_embeddings > 0 {
        eprintln!("Skipped {missing_embeddings} labeled tracks with no embedding.");
    }
    if missing_features > 0 {
        eprintln!(
            "Warning: {missing_features} labeled tracks have no computed features and will \
             train on their embedding alone."
        );
    }

    Ok((samples, paths, label_names))
}

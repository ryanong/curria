//! Measurement harness for the training defaults (`--epochs`, `--lr`) and the
//! classifier's weight decay. Re-run this before changing them, or when the
//! library has grown enough that the old choice may no longer fit.
//!
//! Every cell trains the production feature layout ([`RETAINED_GROUPS`]) on the
//! same split seeds and reports the mean over them. The seeds deliberately
//! exclude [`SPLIT_SEED`], the split readiness is measured on, so choosing
//! settings here does not tune them to the held-out set the verdicts use.
//!
//! Per-label figures use the 0.5 decision threshold, not calibrated ones, so
//! cells are compared under one fixed rule. Held-out log-loss is reported as
//! the threshold-free headline.
//!
//! ```text
//! cargo run --release --features lab --example sweep_training -- --db <db> [--seeds N]
//! ```

use anyhow::{Context, Result};
use candle_core::Device;
use std::path::PathBuf;

use curria::Library;
use curria::embedding::MUQ_VERSION;
use curria::infra::progress::NoProgress;
use curria::modeling::evaluation::{self, EvalSample, Evaluation, SPLIT_SEED, TrainingSettings};
use curria::modeling::featurization::RETAINED_GROUPS;

const EPOCHS: &[usize] = &[250, 500, 1000, 2000, 4000];
const LEARNING_RATES: &[f64] = &[0.003, 0.01, 0.03];
const WEIGHT_DECAYS: &[f64] = &[0.01, 0.1];
const DEFAULT_SEEDS: usize = 5;

/// Readiness bar: recall must clear the label's prevalence by this margin.
const RECALL_MARGIN: f64 = 0.25;
const PRECISION_FLOOR: f64 = 0.5;

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    let db = flag("--db")
        .map(PathBuf::from)
        .context("usage: --db <path to library.db> [--seeds N]")?;
    let seed_count: usize = flag("--seeds")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(DEFAULT_SEEDS);
    let seeds: Vec<u64> = (1..=seed_count as u64)
        .map(|i| SPLIT_SEED + 1000 * i)
        .collect();

    let library = Library::open_with(&db, Default::default())?;
    let (samples, label_names) = load_samples(&library)?;
    eprintln!(
        "{} labeled tracks, labels {label_names:?}, {} seeds",
        samples.len(),
        seeds.len()
    );

    print!("epochs,lr,weight_decay,log_loss,overall,in_sample,labels_passing");
    for name in &label_names {
        print!(",{name}_recall,{name}_precision,{name}_margin");
    }
    println!();

    for &weight_decay in WEIGHT_DECAYS {
        for &learning_rate in LEARNING_RATES {
            for &epochs in EPOCHS {
                let cell = measure(
                    &samples,
                    &label_names,
                    epochs,
                    learning_rate,
                    weight_decay,
                    &seeds,
                )?;
                println!("{}", cell.csv_row(epochs, learning_rate, weight_decay));
                eprintln!("done: {epochs} epochs, lr {learning_rate}, wd {weight_decay}");
            }
        }
    }
    Ok(())
}

/// Means over the split seeds for one (epochs, lr, weight decay) cell.
struct Cell {
    log_loss: f64,
    overall: f64,
    in_sample: f64,
    /// Per label: (recall, precision, prevalence).
    per_label: Vec<(f64, f64, f64)>,
}

impl Cell {
    fn passing(&self) -> usize {
        self.per_label
            .iter()
            .filter(|(recall, precision, prevalence)| {
                *recall >= prevalence + RECALL_MARGIN && *precision >= PRECISION_FLOOR
            })
            .count()
    }

    fn csv_row(&self, epochs: usize, learning_rate: f64, weight_decay: f64) -> String {
        let mut row = format!(
            "{epochs},{learning_rate},{weight_decay},{:.4},{:.4},{:.4},{}",
            self.log_loss,
            self.overall,
            self.in_sample,
            self.passing()
        );
        for (recall, precision, prevalence) in &self.per_label {
            row.push_str(&format!(
                ",{recall:.4},{precision:.4},{:.4}",
                recall - prevalence
            ));
        }
        row
    }
}

fn measure(
    samples: &[EvalSample],
    label_names: &[String],
    epochs: usize,
    learning_rate: f64,
    weight_decay: f64,
    seeds: &[u64],
) -> Result<Cell> {
    let n_labels = label_names.len();
    let mut cell = Cell {
        log_loss: 0.0,
        overall: 0.0,
        in_sample: 0.0,
        per_label: vec![(0.0, 0.0, 0.0); n_labels],
    };
    for &seed in seeds {
        let Evaluation {
            report,
            predictions: probs,
            held_out: test,
        } = evaluation::train_and_evaluate_detailed(
            samples,
            label_names,
            RETAINED_GROUPS,
            TrainingSettings {
                epochs,
                learning_rate,
                weight_decay,
            },
            &Device::Cpu,
            seed,
            &NoProgress,
        )?;
        cell.log_loss += held_out_log_loss(&probs, &test);
        cell.overall += report.overall;
        cell.in_sample += report.in_sample;
        for (slot, metrics) in cell.per_label.iter_mut().zip(&report.per_label) {
            slot.0 += metrics.recall;
            slot.1 += metrics.precision;
            slot.2 += metrics.prevalence_baseline;
        }
    }

    let n = seeds.len() as f64;
    cell.log_loss /= n;
    cell.overall /= n;
    cell.in_sample /= n;
    for slot in &mut cell.per_label {
        *slot = (slot.0 / n, slot.1 / n, slot.2 / n);
    }
    Ok(cell)
}

/// Mean binary cross-entropy over every held-out (track, label) pair that is
/// a clear example.
fn held_out_log_loss(probs: &[Vec<f32>], test: &[&EvalSample]) -> f64 {
    const EPSILON: f64 = 1e-7;
    let mut total = 0.0;
    let mut count = 0usize;
    for (row, sample) in probs.iter().zip(test) {
        for (label, &p) in row
            .iter()
            .enumerate()
            .filter(|(label, _)| sample.is_clear(*label))
        {
            let p = (p as f64).clamp(EPSILON, 1.0 - EPSILON);
            let y = f64::from(u8::from(sample.is_positive(label)));
            total -= y * p.ln() + (1.0 - y) * (1.0 - p).ln();
            count += 1;
        }
    }
    total / count as f64
}

/// Labeled samples through the production repositories, in stable path order
/// so each seed's split is reproducible.
fn load_samples(library: &Library) -> Result<(Vec<EvalSample>, Vec<String>)> {
    let mut labeled: Vec<_> = library
        .catalog()
        .training_set(None)?
        .into_iter()
        .filter(|(_, examples)| !examples.positives.is_empty())
        .collect();
    labeled.sort_by(|a, b| a.0.path.cmp(&b.0.path));

    let label_names: Vec<String> = labeled
        .iter()
        .flat_map(|(_, examples)| examples.positives.iter().cloned())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut songs = library.catalog().song_keys()?;
    let mut samples = Vec::new();
    for (source, examples) in &labeled {
        let Some(clap) = library.embeddings().mean_embedding(source.id)? else {
            continue;
        };
        let Some(muq) = library.muq_embeddings().get(source.id, MUQ_VERSION)? else {
            continue;
        };
        samples.push(EvalSample {
            song: songs
                .remove(&source.id)
                .context("labeled track is not in the catalog")?,
            clap,
            muq: muq.vector,
            computed: library.features().get(source.id)?,
            roles: label_names
                .iter()
                .map(|name| examples.role_for(name))
                .collect(),
            format: evaluation::format_of_path(&source.path),
            duration_secs: source.duration_secs,
        });
    }
    Ok((samples, label_names))
}

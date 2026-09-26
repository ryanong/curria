//! Measure how much of the pre-change accuracy came from tag provenance
//! rather than audio.
//!
//! This reads a database written by the *previous* schema (one mean embedding
//! per track) directly through `rusqlite`, deliberately bypassing `Store` so
//! that opening it does not trigger the migration that clears those
//! embeddings. It then trains two classifiers on the identical split:
//!
//!   A. confounded  — embedding ++ normalized BPM (0.5 sentinel when absent)
//!                    ++ 24-dim key one-hot (zeros when absent), as shipped
//!                    before this change
//!   B. audio-only  — embedding alone, as shipped after it
//!
//! and reports overall held-out top-1 accuracy plus the same number stratified
//! by container format and duration bucket. A wide format gap under A that
//! narrows under B is direct evidence that the removed tag features were
//! carrying provenance.
//!
//! The linear model here is a local copy rather than
//! `curria::modeling::classifier::MultiLabelClassifier`, because the production
//! classifier is hardwired to the audio-only feature width by design; this
//! script needs an arbitrary input dimension to fit the confounded variant.
//!
//! Usage:
//!
//! ```text
//! cargo run --release --example baseline_confounds -- --db /path/to/old/library.db
//! ```

use anyhow::{Context, Result, bail};
use candle_core::{DType, Device, Tensor};
use candle_nn::{Linear, Module, Optimizer, VarBuilder, VarMap, linear, ops};
use rusqlite::{Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};

use curria::modeling::evaluation::{duration_bucket, format_of_path};

/// Training length and step size, overridable with `--epochs` / `--lr`.
///
/// The production defaults (100 epochs at 0.001) barely move a 512-dim linear
/// layer on this library: both variants collapse onto the majority class, so a
/// comparison at those settings measures the base rate and nothing else. These
/// defaults are large enough for the model to actually fit.
const DEFAULT_EPOCHS: usize = 2000;
const DEFAULT_LEARNING_RATE: f64 = 0.01;

/// Chromatic scale used by the removed key encoder, major then minor.
const KEY_DIM: usize = 24;

struct Config {
    epochs: usize,
    learning_rate: f64,
}

struct Sample {
    path: String,
    embedding: Vec<f32>,
    bpm: Option<f64>,
    key: Option<String>,
    duration_secs: Option<f64>,
    labels: Vec<f32>,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let db = args
        .iter()
        .position(|a| a == "--db")
        .and_then(|i| args.get(i + 1))
        .context("usage: --db <path to old-schema library.db>")?;

    let flag = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let config = Config {
        epochs: flag("--epochs")
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(DEFAULT_EPOCHS),
        learning_rate: flag("--lr")
            .map(|v| v.parse())
            .transpose()?
            .unwrap_or(DEFAULT_LEARNING_RATE),
    };

    let conn = Connection::open(db).with_context(|| format!("failed to open {db}"))?;

    let (samples, label_names, new_schema) = load_samples(&conn)?;
    if samples.is_empty() {
        bail!("no labeled tracks with embeddings found in {db}");
    }

    let holdout = load_holdout(&conn)?;
    let (train, test): (Vec<&Sample>, Vec<&Sample>) = match &holdout {
        Some(paths) => {
            // Reuse the exact split the 80.2% figure was measured on.
            samples.iter().partition(|s| !paths.contains(&s.path))
        }
        None => {
            // Deterministic 80/20 fallback, stable across runs.
            samples
                .iter()
                .enumerate()
                .partition(|(i, _)| i % 5 != 0)
                .pipe_split()
        }
    };

    println!(
        "Embeddings: {}",
        if new_schema {
            "adaptive per-chunk mean (`track_embeddings.mean_embedding`)"
        } else {
            "legacy fixed-4-chunk mean (`embeddings.embedding`)"
        }
    );
    println!(
        "Loaded {} labeled tracks ({} labels: {:?})",
        samples.len(),
        label_names.len(),
        label_names
    );
    println!(
        "Training: {} epochs at lr {}",
        config.epochs, config.learning_rate
    );
    println!(
        "Split: {} train / {} held out{}",
        train.len(),
        test.len(),
        if holdout.is_some() {
            " (from the stored `holdout` table)"
        } else {
            " (deterministic 80/20 fallback)"
        }
    );

    let device = Device::Cpu;
    let num_labels = label_names.len();

    let confounded = evaluate(
        "A. CONFOUNDED (embedding + BPM + key) — the pre-change feature set",
        &train,
        &test,
        num_labels,
        &device,
        &config,
        confounded_features,
    )?;

    let audio_only = evaluate(
        "B. AUDIO-ONLY (embedding) — the post-change feature set",
        &train,
        &test,
        num_labels,
        &device,
        &config,
        |s| s.embedding.clone(),
    )?;

    println!("\n{:=<72}", "");
    println!("SUMMARY");
    println!("{:=<72}", "");
    println!(
        "{:<28} {:>12} {:>14} {:>14}",
        "", "overall", "format gap", "duration gap"
    );
    for (name, report) in [("A. confounded", &confounded), ("B. audio-only", &audio_only)] {
        println!(
            "{:<28} {:>11.1}% {:>13} {:>14}",
            name,
            report.overall * 100.0,
            report
                .format_gap
                .map(|g| format!("{:.1} pp", g * 100.0))
                .unwrap_or_else(|| "n/a".into()),
            report
                .duration_gap
                .map(|g| format!("{:.1} pp", g * 100.0))
                .unwrap_or_else(|| "n/a".into()),
        );
    }
    if new_schema {
        println!(
            "\nNote: these embeddings came from the ADAPTIVE per-chunk analyzer. Compare\n\
             against a run on a pre-migration copy of the database to separate the\n\
             chunking change from the tag-feature removal."
        );
    } else {
        println!(
            "\nNote: these embeddings were produced by the OLD fixed-4-chunk analyzer, so\n\
             this isolates the tag-feature removal only. Adaptive chunking is measured\n\
             separately, after a re-ingest."
        );
    }

    Ok(())
}

/// The feature builder deleted from `src/classifier.rs` by this change,
/// reproduced here so the pre-change number can still be measured.
fn confounded_features(s: &Sample) -> Vec<f32> {
    let mut features = s.embedding.clone();

    // Normalized BPM with a 0.5 sentinel standing in for "no BPM tag" — the
    // sentinel is exactly the provenance signal this change removes.
    features.push(match s.bpm {
        Some(bpm) if bpm > 0.0 => ((bpm - 60.0) / 140.0) as f32,
        _ => 0.5,
    });

    // 24-dim key one-hot, all zeros when the key tag is absent.
    let mut key_vec = vec![0.0f32; KEY_DIM];
    if let Some(index) = s.key.as_deref().and_then(encode_musical_key) {
        key_vec[index] = 1.0;
    }
    features.extend(key_vec);

    features
}

/// Map a key name such as `Am` or `F#` onto the 24-dim major/minor index.
fn encode_musical_key(key: &str) -> Option<usize> {
    const NOTES: [&str; 12] = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    let trimmed = key.trim();
    if trimmed.is_empty() {
        return None;
    }

    let minor = trimmed.to_lowercase().ends_with('m')
        || trimmed.to_lowercase().contains("min");
    let root: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_alphabetic() || *c == '#' || *c == 'b')
        .collect();
    let root = root.trim_end_matches(['m', 'M']).to_string();

    let normalized = match root.as_str() {
        "Db" => "C#".to_string(),
        "Eb" => "D#".to_string(),
        "Gb" => "F#".to_string(),
        "Ab" => "G#".to_string(),
        "Bb" => "A#".to_string(),
        other => {
            let mut chars = other.chars();
            match chars.next() {
                Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
                None => return None,
            }
        }
    };

    let position = NOTES.iter().position(|n| *n == normalized)?;
    Some(if minor { position + 12 } else { position })
}

struct Report {
    overall: f64,
    format_gap: Option<f64>,
    duration_gap: Option<f64>,
}

fn evaluate(
    heading: &str,
    train: &[&Sample],
    test: &[&Sample],
    num_labels: usize,
    device: &Device,
    config: &Config,
    features_of: impl Fn(&Sample) -> Vec<f32>,
) -> Result<Report> {
    let train_features: Vec<Vec<f32>> = train.iter().map(|s| features_of(s)).collect();
    let test_features: Vec<Vec<f32>> = test.iter().map(|s| features_of(s)).collect();
    let dim = train_features[0].len();

    let model = LocalClassifier::new(dim, num_labels, device)?;
    let in_sample = model.train(
        &stack(&train_features, dim, device)?,
        &stack(
            &train.iter().map(|s| s.labels.clone()).collect::<Vec<_>>(),
            num_labels,
            device,
        )?,
        config,
    )?;

    let probs = model
        .predict(&stack(&test_features, dim, device)?)?
        .flatten_all()?
        .to_vec1::<f32>()?;
    let rows: Vec<Vec<f32>> = probs.chunks(num_labels).map(|c| c.to_vec()).collect();

    let overall = top1(&rows, test);

    // Majority-label floor from the training split only.
    let mut counts = vec![0usize; num_labels];
    for s in train {
        for (i, v) in s.labels.iter().enumerate() {
            if *v >= 0.5 {
                counts[i] += 1;
            }
        }
    }
    let majority = counts
        .iter()
        .enumerate()
        .max_by_key(|(_, c)| **c)
        .map(|(i, _)| i)
        .unwrap_or(0);
    let floor = test
        .iter()
        .filter(|s| s.labels.get(majority).copied().unwrap_or(0.0) >= 0.5)
        .count() as f64
        / test.len() as f64;

    println!("\n{:-<72}", "");
    println!("{heading}");
    println!("{:-<72}", "");
    println!("  feature dim:            {dim}");
    println!("  in-sample top-1:        {:>6.1}%", in_sample * 100.0);
    println!("  overall held-out top-1: {:>6.1}%", overall * 100.0);
    println!("  majority-label floor:   {:>6.1}%", floor * 100.0);
    if (overall - floor).abs() < 1e-9 && (in_sample - floor).abs() < 0.05 {
        println!(
            "  WARNING: held-out accuracy sits on the majority floor and the model\n\
             \x20          never fit in-sample either \u{2014} these numbers say nothing about\n\
             \x20          features. Raise --epochs / --lr."
        );
    }

    let by_format = strata(&rows, test, |s| format_of_path(&s.path));
    let by_duration = strata(&rows, test, |s| duration_bucket(s.duration_secs).to_string());

    println!("\n  By file format:");
    print_strata(&by_format);
    println!("\n  By duration bucket:");
    print_strata(&by_duration);

    Ok(Report {
        overall,
        format_gap: gap(&by_format, 10),
        duration_gap: gap(&by_duration, 10),
    })
}

fn print_strata(strata: &[(String, usize, f64)]) {
    println!("  {:<12} {:>6} {:>10}", "stratum", "n", "accuracy");
    for (name, n, accuracy) in strata {
        println!("  {:<12} {:>6} {:>9.1}%", name, n, accuracy * 100.0);
    }
    if let Some(g) = gap(strata, 10) {
        println!("  max gap (n>=10): {:.1} pp", g * 100.0);
    }
}

fn gap(strata: &[(String, usize, f64)], min_n: usize) -> Option<f64> {
    let considered: Vec<f64> = strata
        .iter()
        .filter(|(_, n, _)| *n >= min_n)
        .map(|(_, _, a)| *a)
        .collect();
    if considered.len() < 2 {
        return None;
    }
    Some(
        considered.iter().cloned().fold(f64::MIN, f64::max)
            - considered.iter().cloned().fold(f64::MAX, f64::min),
    )
}

fn strata(
    rows: &[Vec<f32>],
    samples: &[&Sample],
    key: impl Fn(&Sample) -> String,
) -> Vec<(String, usize, f64)> {
    let mut groups: HashMap<String, (Vec<Vec<f32>>, Vec<&Sample>)> = HashMap::new();
    for (row, sample) in rows.iter().zip(samples.iter()) {
        let entry = groups.entry(key(sample)).or_default();
        entry.0.push(row.clone());
        entry.1.push(*sample);
    }
    let mut out: Vec<(String, usize, f64)> = groups
        .into_iter()
        .map(|(name, (r, s))| (name, s.len(), top1(&r, &s)))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn top1(rows: &[Vec<f32>], samples: &[&Sample]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let correct = rows
        .iter()
        .zip(samples.iter())
        .filter(|(row, sample)| {
            let best = row
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(i, _)| i)
                .unwrap_or(0);
            sample.labels.get(best).copied().unwrap_or(0.0) >= 0.5
        })
        .count();
    correct as f64 / samples.len() as f64
}

fn stack(rows: &[Vec<f32>], dim: usize, device: &Device) -> Result<Tensor> {
    let flat: Vec<f32> = rows.iter().flat_map(|r| r.clone()).collect();
    Ok(Tensor::from_vec(flat, &[rows.len(), dim], device)?)
}

/// Same architecture and loss as the production classifier, but with a
/// configurable input width.
struct LocalClassifier {
    linear: Linear,
    var_map: VarMap,
    device: Device,
}

impl LocalClassifier {
    fn new(dim: usize, num_labels: usize, device: &Device) -> Result<Self> {
        let var_map = VarMap::new();
        let vb = VarBuilder::from_varmap(&var_map, DType::F32, device);
        let linear = linear(dim, num_labels, vb.pp("classifier"))?;
        Ok(Self {
            linear,
            var_map,
            device: device.clone(),
        })
    }

    /// Train, returning in-sample top-1 accuracy so a model that never fit is
    /// visible instead of being silently reported as a held-out result.
    fn train(&self, features: &Tensor, labels: &Tensor, config: &Config) -> Result<f64> {
        let mut optimizer = candle_nn::AdamW::new(
            self.var_map.all_vars(),
            candle_nn::ParamsAdamW {
                lr: config.learning_rate,
                ..Default::default()
            },
        )?;

        for _ in 0..config.epochs {
            let probs = ops::sigmoid(&self.linear.forward(features)?)?;
            let ones = Tensor::ones_like(&probs)?;
            let eps = Tensor::full(1e-7f32, probs.shape(), &self.device)?;
            let loss = {
                let log_p = (&probs + &eps)?.log()?;
                let log_1_p = ((&ones - &probs)? + &eps)?.log()?;
                let bce = (labels * &log_p)? + &((&ones - labels)? * &log_1_p)?;
                bce?.neg()?.mean_all()?
            };
            optimizer.backward_step(&loss)?;
        }

        let probs = self.predict(features)?.flatten_all()?.to_vec1::<f32>()?;
        let truth = labels.flatten_all()?.to_vec1::<f32>()?;
        let rows = labels.dims()[0];
        let num_labels = labels.dims()[1];
        let correct = (0..rows)
            .filter(|r| {
                let row = &probs[r * num_labels..(r + 1) * num_labels];
                let best = row
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
                    .map(|(i, _)| i)
                    .unwrap_or(0);
                truth[r * num_labels + best] >= 0.5
            })
            .count();
        Ok(correct as f64 / rows as f64)
    }

    fn predict(&self, features: &Tensor) -> Result<Tensor> {
        Ok(ops::sigmoid(&self.linear.forward(features)?)?)
    }
}

/// Returns the samples, the label vocabulary, and whether the embeddings came
/// from the new per-chunk schema (adaptive) rather than the old mean column.
fn load_samples(conn: &Connection) -> Result<(Vec<Sample>, Vec<String>, bool)> {
    // Manual labels only: predicted labels are model output, not ground truth.
    let mut label_stmt =
        conn.prepare("SELECT track_id, label FROM labels WHERE source = 'manual'")?;
    let mut assignments: HashMap<i64, Vec<String>> = HashMap::new();
    let mut rows = label_stmt.query([])?;
    while let Some(row) = rows.next()? {
        let track_id: i64 = row.get(0)?;
        let label: String = row.get(1)?;
        assignments.entry(track_id).or_default().push(label);
    }

    let mut label_names: Vec<String> = assignments
        .values()
        .flatten()
        .cloned()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    label_names.sort();

    // Old schema stores one mean vector per track in `embeddings`; the new
    // schema stores per-chunk rows there and the derived mean in
    // `track_embeddings`. Read whichever this database has, so fixed-4 and
    // adaptive embeddings can be compared with identical code and split.
    let new_schema: bool = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'track_embeddings'",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .is_some();

    let query = if new_schema {
        "SELECT t.id, t.path, t.bpm, t.key, t.duration_secs, e.mean_embedding
         FROM tracks t
         INNER JOIN track_embeddings e ON e.track_id = t.id"
    } else {
        "SELECT t.id, t.path, t.bpm, t.key, t.duration_secs, e.embedding
         FROM tracks t
         INNER JOIN embeddings e ON e.track_id = t.id"
    };
    let mut stmt = conn.prepare(query)?;
    let mut rows = stmt.query([])?;
    let mut samples = Vec::new();
    while let Some(row) = rows.next()? {
        let id: i64 = row.get(0)?;
        let Some(labels) = assignments.get(&id) else {
            continue;
        };

        let blob: Vec<u8> = row.get(5)?;
        let embedding: Vec<f32> = blob
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let mut multi_hot = vec![0.0f32; label_names.len()];
        for label in labels {
            if let Some(i) = label_names.iter().position(|n| n == label) {
                multi_hot[i] = 1.0;
            }
        }

        samples.push(Sample {
            path: row.get(1)?,
            embedding,
            bpm: row.get(2)?,
            key: row.get(3)?,
            duration_secs: row.get(4)?,
            labels: multi_hot,
        });
    }

    // Stable order so the fallback split is reproducible.
    samples.sort_by(|a, b| a.path.cmp(&b.path));

    Ok((samples, label_names, new_schema))
}

/// The stored held-out split, when the database records one.
fn load_holdout(conn: &Connection) -> Result<Option<HashSet<String>>> {
    let exists: Option<i64> = conn
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'holdout'",
            [],
            |row| row.get(0),
        )
        .ok();
    if exists.is_none() {
        return Ok(None);
    }

    let mut stmt = conn.prepare("SELECT path FROM holdout")?;
    let mut rows = stmt.query([])?;
    let mut paths = HashSet::new();
    while let Some(row) = rows.next()? {
        paths.insert(row.get::<_, String>(0)?);
    }
    Ok(if paths.is_empty() { None } else { Some(paths) })
}

/// Helper so the fallback split reads as a partition of references.
trait PipeSplit<'a> {
    fn pipe_split(self) -> (Vec<&'a Sample>, Vec<&'a Sample>);
}

impl<'a> PipeSplit<'a> for (Vec<(usize, &'a Sample)>, Vec<(usize, &'a Sample)>) {
    fn pipe_split(self) -> (Vec<&'a Sample>, Vec<&'a Sample>) {
        (
            self.0.into_iter().map(|(_, s)| s).collect(),
            self.1.into_iter().map(|(_, s)| s).collect(),
        )
    }
}

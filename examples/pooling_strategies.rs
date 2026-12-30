//! Does *where* in a track we listen change what the classifier learns?
//!
//! The library samples `clamp(floor(duration/45), 4, 16)` chunks evenly across
//! the 5%–95% span, then collapses them into one track vector with an
//! unweighted mean (`src/embeddings.rs:457-475`). That mean is where a track's
//! build-up, drop and breakdown stop being distinguishable — not the sampling,
//! which reaches all three.
//!
//! This harness re-pools the **already stored** per-chunk embeddings several
//! ways and trains the same linear classifier on each. It reads `embeddings`
//! rows only, so it needs no re-ingest and cannot alter the database.
//!
//! # What the strategies are for
//!
//! Chunk count and chunk position are separate variables, and a naive
//! "adaptive vs fixed 4" comparison confounds them:
//!
//! - `all` vs `spread-4` — same span, different count. Isolates **count**.
//! - `spread-4` vs `centre-4` — same count, different position. Isolates
//!   **position**.
//! - `centre-*` vs `outer-*` — the control. If the middle carries the label,
//!   restricting to it should not hurt and restricting to the edges should.
//! - `concat-*` — the section-differentiated idea: instead of averaging the
//!   middle and the edges together, keep them as **separate blocks** of the
//!   feature vector so the model can weight them differently, and learn that
//!   a build-up predicts something different from a drop. Pooling strategies
//!   cannot express this; only a wider feature vector can.
//!
//! # Reading the result honestly
//!
//! Observed-audio fraction was why chunking went adaptive: a fixed 4×10 s
//! window made the fraction of a track heard fall 23.0% → 3.1% as duration
//! grew, and duration correlates with the labels. A strategy using fewer
//! chunks can therefore win on *overall* accuracy by re-acquiring that
//! confound rather than by hearing better, so the duration-stratified gap is
//! reported beside every number.
//!
//! Splits are **paired**: every strategy is evaluated on the identical held-out
//! sets, and deltas are taken split by split. Comparing means against the
//! spread across splits would understate sensitivity badly, because most of
//! that spread is a split being hard for every strategy alike.
//!
//! The linear model here is a local copy rather than
//! `curria::modeling::classifier::MultiLabelClassifier`, which is hardwired to the
//! 512-d audio-only width by design; the `concat-*` strategies need an
//! arbitrary input dimension. `--calibrate` checks the local model reproduces
//! the production evaluator on a 512-d strategy, so the two are comparable.
//!
//! # Usage
//!
//! ```text
//! cargo run --release --example pooling_strategies -- --db <library.db> [--seeds 31]
//! ```

use anyhow::{Context, Result, bail};
use candle_core::{DType, Device, Tensor};
use candle_nn::{Linear, Module, Optimizer, VarBuilder, VarMap, linear, ops};
use std::collections::HashMap;
use std::path::Path;

use curria::Library;
use curria::catalog::Example;
use curria::catalog::song_key::SongKey;
use curria::embedding::MATCHING_DIM;
use curria::embedding::repository::ChunkEmbedding;
use curria::lab::StderrProgress;
use curria::modeling::device::detect_device;
use curria::modeling::evaluation::{
    self, EvalSample, HOLDOUT_FRACTION, SPLIT_SEED, deterministic_split,
};

/// Hyperparameters the recorded baseline was measured under, held fixed across
/// every strategy so a per-strategy tuning budget cannot confound the result.
const DEFAULT_EPOCHS: usize = 2000;
const DEFAULT_LEARNING_RATE: f64 = 0.01;

/// Number of paired held-out splits each strategy is evaluated over.
const DEFAULT_SEEDS: usize = 31;

struct Config {
    epochs: usize,
    learning_rate: f64,
}

/// A track's chunks in chunk order, plus the variables to stratify by.
struct Track {
    song: SongKey,
    chunks: Vec<ChunkEmbedding>,
    roles: Vec<Option<Example>>,
    format: String,
    duration_secs: Option<f64>,
}

/// How a track's chunk embeddings become one feature vector.
enum Build {
    /// Weighted mean over chunks, L2-normalized. Always 512-d.
    Pool(fn(usize) -> Vec<f64>),
    /// Several weighted means concatenated, each L2-normalized separately, so
    /// the model sees sections as distinct blocks rather than one average.
    Concat(&'static [fn(usize) -> Vec<f64>]),
}

struct Strategy {
    name: &'static str,
    purpose: &'static str,
    build: Build,
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let flag = |name: &str| -> Option<String> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };

    let db = flag("--db").context("usage: --db <library.db> [--seeds N] [--epochs N] [--lr F]")?;
    let seeds: usize = flag("--seeds")
        .map(|v| v.parse())
        .transpose()?
        .unwrap_or(DEFAULT_SEEDS);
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

    let library = Library::open_with(Path::new(&db), Default::default())?;
    let (tracks, label_names) = load_tracks(&library)?;
    if tracks.len() < 5 {
        bail!(
            "Need at least 5 labeled tracks with chunk embeddings, found {}",
            tracks.len()
        );
    }
    describe_corpus(&tracks, &label_names);

    let device = detect_device()?;
    let split_seeds: Vec<u64> = (0..seeds.max(1))
        .map(|k| SPLIT_SEED.wrapping_add((k as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)))
        .collect();

    if args.iter().any(|a| a == "--calibrate") {
        calibrate(
            &tracks,
            &label_names,
            &device,
            &config,
            &split_seeds[..3.min(seeds)],
        )?;
    }

    // `--only` restricts the strategy set, and `--per-split` prints each
    // split's accuracy rather than only the mean. Together they make a
    // *cross-database* comparison possible: variant databases hold the same
    // tracks in the same id order, so a given seed selects the same held-out
    // set in each, and per-split numbers from separate runs can be paired.
    // Without pairing, a 0.6pp difference between two variants cannot be
    // told apart from split luck.
    let only: Option<Vec<String>> =
        flag("--only").map(|v| v.split(',').map(|s| s.trim().to_string()).collect());
    let per_split = args.iter().any(|a| a == "--per-split");

    let mut results: Vec<Outcome> = Vec::new();
    for strategy in strategies() {
        if let Some(names) = &only
            && !names.iter().any(|n| n == strategy.name)
        {
            continue;
        }
        eprintln!("=== {} ===", strategy.name);
        let samples = build_samples(&tracks, &strategy);
        let dim = samples[0].matching.len();
        let mut runs = Vec::new();
        for &seed in &split_seeds {
            runs.push(evaluate(&samples, &label_names, &device, &config, seed)?);
        }
        results.push(Outcome {
            name: strategy.name,
            purpose: strategy.purpose,
            dim,
            mean_chunks_used: mean_chunks_used(&tracks, &strategy),
            runs,
        });
    }

    report(&results, &label_names, &split_seeds);
    if per_split {
        print_per_split(&results);
    }
    Ok(())
}

/// Per-split accuracies, machine-readable, for pairing across databases.
fn print_per_split(results: &[Outcome]) {
    println!("\n# per-split overall accuracy (split_index strategy accuracy)");
    for o in results {
        for (k, run) in o.runs.iter().enumerate() {
            println!("PERSPLIT {k} {} {:.6}", o.name, run.overall);
            // Per-label too: a rare label's accuracy barely moves the overall
            // number, so a strategy can help it substantially while looking
            // flat or slightly negative overall.
            for (idx, acc) in run.per_label.iter().enumerate() {
                if !acc.is_nan() {
                    println!("PERLABEL {k} {} {idx} {acc:.6}", o.name);
                }
            }
        }
    }
}

fn strategies() -> Vec<Strategy> {
    vec![
        Strategy {
            name: "all",
            purpose: "baseline — today's unweighted mean over every chunk",
            build: Build::Pool(|n| vec![1.0; n]),
        },
        Strategy {
            name: "spread-4",
            purpose: "count control — 4 chunks, full span",
            build: Build::Pool(|n| pick(n, &spread_indices(n, 4))),
        },
        Strategy {
            name: "spread-8",
            purpose: "count control — 8 chunks, full span",
            build: Build::Pool(|n| pick(n, &spread_indices(n, 8))),
        },
        Strategy {
            name: "centre-4",
            purpose: "vs spread-4: does position matter, holding count fixed?",
            build: Build::Pool(|n| pick(n, &central_indices(n, 4))),
        },
        Strategy {
            name: "outer-4",
            purpose: "control for centre-4 — 2 earliest and 2 latest chunks",
            build: Build::Pool(|n| pick(n, &outer_indices(n, 4))),
        },
        Strategy {
            name: "centre-half",
            purpose: "middle 50% of the span, count left adaptive",
            build: Build::Pool(|n| band(n, 0.25, 0.75)),
        },
        Strategy {
            name: "outer-half",
            purpose: "control for centre-half — build-up and breakdown only",
            build: Build::Pool(|n| band(n, 0.25, 0.75).into_iter().map(|w| 1.0 - w).collect()),
        },
        Strategy {
            name: "centre-weighted",
            purpose: "soft centre bias — raised cosine, peak at the middle",
            build: Build::Pool(raised_cosine),
        },
        Strategy {
            name: "edge-weighted",
            purpose: "control for centre-weighted — inverted raised cosine",
            build: Build::Pool(|n| raised_cosine(n).into_iter().map(|w| 1.0 - w).collect()),
        },
        Strategy {
            name: "concat-centre-edge",
            purpose: "SECTIONS KEPT SEPARATE: [middle | edges], not averaged together",
            build: Build::Concat(&[
                |n| band(n, 0.25, 0.75),
                |n| band(n, 0.25, 0.75).into_iter().map(|w| 1.0 - w).collect(),
            ]),
        },
        Strategy {
            name: "concat-thirds",
            purpose: "SECTIONS KEPT SEPARATE: [build-up | middle | breakdown]",
            build: Build::Concat(&[
                |n| band(n, 0.0, 0.333),
                |n| band(n, 0.334, 0.666),
                |n| band(n, 0.667, 1.0),
            ]),
        },
    ]
}

// ── chunk selection ─────────────────────────────────────────────────────

fn relative_position(i: usize, n: usize) -> f64 {
    if n <= 1 {
        0.5
    } else {
        i as f64 / (n - 1) as f64
    }
}

fn pick(n: usize, selected: &[usize]) -> Vec<f64> {
    let mut w = vec![0.0; n];
    for &i in selected {
        if i < n {
            w[i] = 1.0;
        }
    }
    w
}

fn spread_indices(n: usize, k: usize) -> Vec<usize> {
    if n == 0 || k == 0 {
        return Vec::new();
    }
    if n <= k {
        return (0..n).collect();
    }
    let mut out: Vec<usize> = (0..k)
        .map(|i| ((i as f64) * (n - 1) as f64 / (k - 1).max(1) as f64).round() as usize)
        .collect();
    out.dedup();
    out
}

fn central_indices(n: usize, k: usize) -> Vec<usize> {
    if n == 0 || k == 0 {
        return Vec::new();
    }
    let centre = (n as f64 - 1.0) / 2.0;
    let mut by_distance: Vec<usize> = (0..n).collect();
    by_distance.sort_by(|&a, &b| {
        let da = (a as f64 - centre).abs();
        let db = (b as f64 - centre).abs();
        da.partial_cmp(&db)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    by_distance.truncate(k.min(n));
    by_distance.sort_unstable();
    by_distance
}

fn outer_indices(n: usize, k: usize) -> Vec<usize> {
    if n == 0 || k == 0 {
        return Vec::new();
    }
    if n <= k {
        return (0..n).collect();
    }
    let half = k / 2;
    let mut out: Vec<usize> = (0..half).collect();
    out.extend((n - (k - half))..n);
    out.sort_unstable();
    out.dedup();
    out
}

fn band(n: usize, lo: f64, hi: f64) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let rel = relative_position(i, n);
            if rel >= lo && rel <= hi { 1.0 } else { 0.0 }
        })
        .collect()
}

fn raised_cosine(n: usize) -> Vec<f64> {
    (0..n)
        .map(|i| {
            let rel = relative_position(i, n);
            0.5 * (1.0 + (std::f64::consts::PI * (2.0 * rel - 1.0)).cos())
        })
        .collect()
}

// ── pooling ─────────────────────────────────────────────────────────────

/// Weighted mean of a track's chunk embeddings, L2-normalized. Mirrors
/// `embeddings::mean_embedding` when every weight is equal.
fn pool(chunks: &[ChunkEmbedding], weights: &[f64]) -> Option<Vec<f32>> {
    let total: f64 = weights.iter().sum();
    if total <= 0.0 || chunks.is_empty() {
        return None;
    }
    let mut acc = vec![0.0f64; MATCHING_DIM];
    for (chunk, &w) in chunks.iter().zip(weights.iter()) {
        if w == 0.0 {
            continue;
        }
        for (a, e) in acc.iter_mut().zip(chunk.embedding.iter()) {
            *a += w * *e as f64;
        }
    }
    let mut out: Vec<f32> = acc.iter().map(|a| (a / total) as f32).collect();
    let norm: f32 = out.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut out {
            *x /= norm;
        }
    }
    Some(out)
}

/// Build one track's feature vector under a strategy.
///
/// A block that selects no chunk for a given track falls back to the full
/// mean rather than to zeros: a zero block would tell the model "this track
/// is short", which is a duration signal, and duration correlates with the
/// labels. The fallback keeps the block musically meaningful instead.
fn features_for(track: &Track, strategy: &Strategy) -> Vec<f32> {
    let n = track.chunks.len();
    let full = vec![1.0; n];
    match &strategy.build {
        Build::Pool(w) => pool(&track.chunks, &w(n))
            .or_else(|| pool(&track.chunks, &full))
            .expect("non-empty chunks"),
        Build::Concat(blocks) => {
            let mut out = Vec::with_capacity(MATCHING_DIM * blocks.len());
            for w in blocks.iter() {
                let block = pool(&track.chunks, &w(n))
                    .or_else(|| pool(&track.chunks, &full))
                    .expect("non-empty chunks");
                out.extend(block);
            }
            out
        }
    }
}

fn build_samples(tracks: &[Track], strategy: &Strategy) -> Vec<EvalSample> {
    tracks
        .iter()
        .map(|track| {
            EvalSample {
                song: track.song.clone(),
                // The pooled vector rides in `matching`; there are no computed
                // features in this harness, so `computed` stays `None` and the
                // standardizer contributes zero dimensions.
                matching: features_for(track, strategy),
                tagging: Vec::new(),
                computed: None,
                roles: track.roles.clone(),
                format: track.format.clone(),
                duration_secs: track.duration_secs,
            }
        })
        .collect()
}

fn mean_chunks_used(tracks: &[Track], strategy: &Strategy) -> f64 {
    if tracks.is_empty() {
        return 0.0;
    }
    let count_nonzero = |w: Vec<f64>| w.iter().filter(|x| **x > 0.0).count().max(1);
    let total: usize = tracks
        .iter()
        .map(|t| {
            let n = t.chunks.len();
            match &strategy.build {
                Build::Pool(w) => count_nonzero(w(n)),
                // Concat sees every chunk the blocks jointly cover.
                Build::Concat(blocks) => {
                    let mut union = vec![0.0f64; n];
                    for w in blocks.iter() {
                        for (u, v) in union.iter_mut().zip(w(n)) {
                            *u += v;
                        }
                    }
                    count_nonzero(union)
                }
            }
        })
        .sum();
    total as f64 / tracks.len() as f64
}

// ── data ────────────────────────────────────────────────────────────────

/// Labeled tracks that have chunk embeddings, in a fixed order.
fn load_tracks(library: &Library) -> Result<(Vec<Track>, Vec<String>)> {
    let labeled = library
        .labels()
        .training_set(None)?
        .into_iter()
        .filter(|(_, examples)| !examples.positives.is_empty())
        .collect::<Vec<_>>();

    let mut label_names: Vec<String> = labeled
        .iter()
        .flat_map(|(_, examples)| examples.positives.iter().cloned())
        .collect::<std::collections::HashSet<_>>()
        .into_iter()
        .collect();
    label_names.sort();
    if label_names.is_empty() {
        bail!("No manually labeled tracks found; nothing to evaluate.");
    }

    let mut ordered = labeled;
    ordered.sort_by_key(|(track, _)| track.id);

    let mut tracks = Vec::new();
    let mut without_chunks = 0usize;
    let mut songs = library.catalog().song_keys()?;
    for (record, examples) in ordered {
        let chunks = library.embeddings().chunk_embeddings(record.id)?;
        if chunks.is_empty() {
            without_chunks += 1;
            continue;
        }
        if chunks.iter().any(|c| c.embedding.len() != MATCHING_DIM) {
            bail!(
                "Track {} has a chunk embedding of unexpected width",
                record.id
            );
        }

        tracks.push(Track {
            song: songs
                .remove(&record.id)
                .context("labeled track is not in the catalog")?,
            chunks,
            roles: label_names
                .iter()
                .map(|name| examples.role_for(name))
                .collect(),
            format: evaluation::format_of_path(&record.path),
            duration_secs: record.duration_secs,
        });
    }

    if without_chunks > 0 {
        eprintln!("Skipping {without_chunks} labeled tracks with no chunk embeddings.");
    }
    Ok((tracks, label_names))
}

// ── model ───────────────────────────────────────────────────────────────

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

    fn train(&self, features: &Tensor, labels: &Tensor, config: &Config) -> Result<()> {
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
        Ok(())
    }

    fn predict(&self, features: &Tensor) -> Result<Tensor> {
        Ok(ops::sigmoid(&self.linear.forward(features)?)?)
    }
}

fn stack(rows: &[Vec<f32>], dim: usize, device: &Device) -> Result<Tensor> {
    let n = rows.len();
    let flat: Vec<f32> = rows.iter().flat_map(|r| r.iter().copied()).collect();
    Ok(Tensor::from_vec(flat, &[n, dim], device)?)
}

/// One held-out evaluation: overall, per-label, and the two confound gaps.
struct Run {
    overall: f64,
    per_label: Vec<f64>,
    format_gap: Option<f64>,
    duration_gap: Option<f64>,
}

fn evaluate(
    samples: &[EvalSample],
    label_names: &[String],
    device: &Device,
    config: &Config,
    seed: u64,
) -> Result<Run> {
    let num_labels = label_names.len();
    let (train, test) = deterministic_split(samples, HOLDOUT_FRACTION, seed);
    let dim = samples[0].matching.len();

    let train_x = stack(
        &train.iter().map(|s| s.matching.clone()).collect::<Vec<_>>(),
        dim,
        device,
    )?;
    let train_y = stack(
        &train
            .iter()
            .map(|s| targets(s, num_labels))
            .collect::<Vec<_>>(),
        num_labels,
        device,
    )?;

    let model = LocalClassifier::new(dim, num_labels, device)?;
    model.train(&train_x, &train_y, config)?;

    let test_x = stack(
        &test.iter().map(|s| s.matching.clone()).collect::<Vec<_>>(),
        dim,
        device,
    )?;
    let flat = model.predict(&test_x)?.flatten_all()?.to_vec1::<f32>()?;
    let rows: Vec<Vec<f32>> = flat.chunks(num_labels).map(|c| c.to_vec()).collect();

    let per_label = (0..num_labels)
        .map(|idx| {
            let members: Vec<usize> = (0..test.len())
                .filter(|&i| test[i].is_positive(idx))
                .collect();
            if members.is_empty() {
                return f64::NAN;
            }
            let correct = members.iter().filter(|&&i| argmax(&rows[i]) == idx).count();
            correct as f64 / members.len() as f64
        })
        .collect();

    Ok(Run {
        overall: top1(&rows, &test),
        per_label,
        format_gap: gap(&rows, &test, |s| s.format.clone()),
        duration_gap: gap(&rows, &test, |s| {
            evaluation::duration_bucket(s.duration_secs).to_string()
        }),
    })
}

/// 1 for each label the sample is a positive example of, 0 otherwise.
fn targets(sample: &EvalSample, num_labels: usize) -> Vec<f32> {
    (0..num_labels)
        .map(|label| f32::from(sample.is_positive(label)))
        .collect()
}

fn argmax(row: &[f32]) -> usize {
    row.iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

fn top1(rows: &[Vec<f32>], test: &[&EvalSample]) -> f64 {
    if test.is_empty() {
        return 0.0;
    }
    let correct = rows
        .iter()
        .zip(test.iter())
        .filter(|(row, s)| s.is_positive(argmax(row)))
        .count();
    correct as f64 / test.len() as f64
}

/// Largest accuracy gap between strata holding at least 10 samples.
fn gap(
    rows: &[Vec<f32>],
    test: &[&EvalSample],
    key: impl Fn(&EvalSample) -> String,
) -> Option<f64> {
    let mut groups: HashMap<String, (usize, usize)> = HashMap::new();
    for (row, s) in rows.iter().zip(test.iter()) {
        let entry = groups.entry(key(s)).or_default();
        entry.1 += 1;
        if s.is_positive(argmax(row)) {
            entry.0 += 1;
        }
    }
    let accs: Vec<f64> = groups
        .values()
        .filter(|(_, n)| *n >= 10)
        .map(|(c, n)| *c as f64 / *n as f64)
        .collect();
    if accs.len() < 2 {
        return None;
    }
    Some(
        accs.iter().cloned().fold(f64::MIN, f64::max)
            - accs.iter().cloned().fold(f64::MAX, f64::min),
    )
}

/// Check the local model reproduces the production evaluator on a 512-d
/// strategy, so `concat-*` results measured here stay comparable to the
/// numbers training reports.
fn calibrate(
    tracks: &[Track],
    label_names: &[String],
    device: &Device,
    config: &Config,
    seeds: &[u64],
) -> Result<()> {
    let strategy = Strategy {
        name: "all",
        purpose: "",
        build: Build::Pool(|n| vec![1.0; n]),
    };
    let samples = build_samples(tracks, &strategy);

    println!("\n{:=<72}", "");
    println!("Calibration: local model vs production `evaluation::train_and_evaluate_seeded`");
    println!("{:=<72}", "");
    println!(
        "{:<14} {:>10} {:>12} {:>10}",
        "seed", "local", "production", "diff"
    );
    let settings = evaluation::TrainingSettings {
        epochs: config.epochs,
        learning_rate: config.learning_rate,
        weight_decay: curria::modeling::classifier::DEFAULT_WEIGHT_DECAY,
    };
    for &seed in seeds {
        let local = evaluate(&samples, label_names, device, config, seed)?.overall;
        let production = evaluation::train_and_evaluate_seeded(
            &samples,
            label_names,
            &[],
            settings,
            device,
            seed,
            &StderrProgress,
        )?
        .overall;
        println!(
            "{:<14} {:>9.1}% {:>11.1}% {:>+9.1}pp",
            seed % 100_000,
            local * 100.0,
            production * 100.0,
            (local - production) * 100.0
        );
    }
    Ok(())
}

// ── reporting ───────────────────────────────────────────────────────────

struct Outcome {
    name: &'static str,
    purpose: &'static str,
    dim: usize,
    mean_chunks_used: f64,
    runs: Vec<Run>,
}

impl Outcome {
    fn overall(&self) -> Vec<f64> {
        self.runs.iter().map(|r| r.overall).collect()
    }
    fn mean_overall(&self) -> f64 {
        mean(&self.overall())
    }
    fn mean_format_gap(&self) -> Option<f64> {
        let v: Vec<f64> = self.runs.iter().filter_map(|r| r.format_gap).collect();
        (!v.is_empty()).then(|| mean(&v))
    }
    fn mean_duration_gap(&self) -> Option<f64> {
        let v: Vec<f64> = self.runs.iter().filter_map(|r| r.duration_gap).collect();
        (!v.is_empty()).then(|| mean(&v))
    }
    fn mean_per_label(&self, idx: usize) -> f64 {
        let v: Vec<f64> = self
            .runs
            .iter()
            .filter_map(|r| r.per_label.get(idx).copied().filter(|x| !x.is_nan()))
            .collect();
        mean(&v)
    }
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

fn describe_corpus(tracks: &[Track], label_names: &[String]) {
    let mut by_count: HashMap<usize, usize> = HashMap::new();
    for t in tracks {
        *by_count.entry(t.chunks.len()).or_default() += 1;
    }
    let indistinguishable = tracks.iter().filter(|t| t.chunks.len() <= 4).count();
    let total_chunks: usize = tracks.iter().map(|t| t.chunks.len()).sum();

    println!("\n{:=<72}", "");
    println!("Corpus");
    println!("{:=<72}", "");
    println!("  labeled tracks with embeddings: {}", tracks.len());
    println!("  chunk embeddings pooled:        {total_chunks}");
    println!("  labels:                         {label_names:?}");
    println!(
        "\n  {} of {} tracks have <= 4 chunks, where `all`, `spread-4` and\n  \
         `centre-4` select the same audio. Differences between those strategies\n  \
         are carried by the remaining {} tracks only.",
        indistinguishable,
        tracks.len(),
        tracks.len() - indistinguishable
    );
}

fn report(results: &[Outcome], label_names: &[String], seeds: &[u64]) {
    println!("\n{:=<95}", "");
    println!(
        "Held-out accuracy by strategy ({} paired splits)",
        seeds.len()
    );
    println!("{:=<95}", "");
    print!(
        "{:<20} {:>5} {:>7} {:>8} {:>8} {:>8}",
        "strategy", "dim", "chunks", "overall", "fmt gap", "dur gap"
    );
    for name in label_names {
        print!(" {:>8}", &name[..name.len().min(8)]);
    }
    println!();

    for o in results {
        print!(
            "{:<20} {:>5} {:>7.1} {:>7.1}% {:>7} {:>7}",
            o.name,
            o.dim,
            o.mean_chunks_used,
            o.mean_overall() * 100.0,
            o.mean_format_gap()
                .map(|g| format!("{:.1}pp", g * 100.0))
                .unwrap_or("-".into()),
            o.mean_duration_gap()
                .map(|g| format!("{:.1}pp", g * 100.0))
                .unwrap_or("-".into()),
        );
        for idx in 0..label_names.len() {
            print!(" {:>7.1}%", o.mean_per_label(idx) * 100.0);
        }
        println!();
    }

    let Some(base) = results.iter().find(|r| r.name == "all") else {
        return;
    };

    println!("\n{:=<95}", "");
    println!("Paired deltas against `all`, the strategy in production today");
    println!("{:=<95}", "");
    println!(
        "{:<20} {:>9} {:>19} {:>8}   tests",
        "strategy", "mean", "per-split range", "wins"
    );

    for o in results.iter().filter(|r| r.name != "all") {
        let deltas: Vec<f64> = o
            .runs
            .iter()
            .zip(base.runs.iter())
            .map(|(a, b)| a.overall - b.overall)
            .collect();
        let lo = deltas.iter().cloned().fold(f64::MAX, f64::min);
        let hi = deltas.iter().cloned().fold(f64::MIN, f64::max);
        let wins = deltas.iter().filter(|d| **d > 0.0).count();
        // Paired standard error: the spread of the *differences*, which is
        // what decides whether an effect is real, not the spread of either
        // strategy's own accuracy across splits.
        let m = mean(&deltas);
        let sd = (deltas.iter().map(|d| (d - m).powi(2)).sum::<f64>()
            / (deltas.len().saturating_sub(1)).max(1) as f64)
            .sqrt();
        let se = sd / (deltas.len() as f64).sqrt();

        println!(
            "{:<20} {:>+7.1}pp {:>+7.1} to {:>+5.1}pp {:>4}/{:<3}  {}  (±{:.1}pp se)",
            o.name,
            m * 100.0,
            lo * 100.0,
            hi * 100.0,
            wins,
            deltas.len(),
            o.purpose,
            se * 100.0
        );
    }

    println!(
        "\n`wins` counts splits where the strategy beat `all`; `se` is the standard\n\
         error of the paired difference. A mean delta smaller than about two\n\
         standard errors is not distinguishable from noise.\n\n\
         A strategy that raises overall accuracy while widening the duration gap\n\
         has most likely re-acquired the duration confound that adaptive chunking\n\
         removed, rather than learned to hear better."
    );
}

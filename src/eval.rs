//! Held-out evaluation, stratified by the variables known to confound this
//! library.
//!
//! The pre-change 80.2% figure was a single number measured on a split that
//! shared the library's format distribution, so it could not distinguish
//! "the model hears music" from "the model reads the container format".
//! Everything here exists to make that distinction visible: an overall
//! held-out number plus the same number broken down by file format and by
//! duration bucket, both of which correlate with the labels.

use anyhow::{Result, bail};
use candle_core::{Device, Tensor};
use std::collections::HashMap;

use crate::analysis::AudioFeatures;
use crate::classifier::{DEFAULT_WEIGHT_DECAY, MultiLabelClassifier};
use crate::featurization::{FeatureGroup, FeatureStandardizer, build_feature_vector};

/// Fraction of labeled samples held out from training for evaluation.
pub const HOLDOUT_FRACTION: f64 = 0.2;

/// Fixed seed so the held-out split is reproducible across runs, and so
/// before/after accuracy numbers are measured on the same partition.
pub const SPLIT_SEED: u64 = 0x5EED_2026;

/// One labeled example, plus the confounding variables to stratify by.
///
/// The sample holds the *ingredients* of a feature vector rather than the
/// vector itself, because standardization statistics must be fit after the
/// split and never before it. Handing this type a finished vector would make
/// the leak in D5 unrepresentable in the type and trivially easy to write.
#[derive(Debug, Clone)]
pub struct EvalSample {
    /// The track-level CLAP embedding.
    pub embedding: Vec<f32>,
    /// Computed audio features, `None` for a track with no analysis row.
    pub computed: Option<AudioFeatures>,
    /// Multi-hot label vector.
    pub labels: Vec<f32>,
    /// Lowercase container extension, e.g. `mp3` / `m4a`.
    pub format: String,
    pub duration_secs: Option<f64>,
}

/// Accuracy within one stratum of the held-out set.
#[derive(Debug, Clone)]
pub struct Stratum {
    pub name: String,
    pub n: usize,
    pub accuracy: f64,
}

/// Held-out metrics for a single label.
///
/// The headline figure is [`LabelMetrics::recall`]: the fraction of a label's
/// true examples that were recovered. That is the number the baseline in this
/// change's proposal quotes (FLOWING 92.0% … LYRICAL 17.8%), and it is the one
/// a high overall top-1 can conceal — a rare label can be almost entirely
/// missed while the overall figure stays healthy. Precision is reported
/// alongside because recall alone is gamed by a label that always fires, and
/// precision alone by one that almost never does; both are surfaced so neither
/// can hide.
#[derive(Debug, Clone)]
pub struct LabelMetrics {
    pub name: String,
    /// Positive examples of this label in the training split.
    pub n_train_positive: usize,
    /// Positive examples of this label in the held-out set.
    pub n_test_positive: usize,
    /// Binary label accuracy `(TP + TN) / N`. Reported for completeness; for a
    /// rare label it is dominated by true negatives and is *not* the headline.
    pub accuracy: f64,
    /// `TP / (TP + FP)` at the 0.5 decision threshold.
    pub precision: f64,
    /// `TP / (TP + FN)` at the 0.5 decision threshold.
    pub recall: f64,
    /// Chance recall: the label's prevalence in the held-out set. A predictor
    /// that guessed "positive" in proportion to this would score this much.
    pub prevalence_baseline: f64,
}

/// A full held-out evaluation.
#[derive(Debug, Clone)]
pub struct EvalReport {
    pub n_train: usize,
    pub n_test: usize,
    /// Held-out top-1 accuracy over the whole test set.
    pub overall: f64,
    /// Top-1 accuracy on the training set itself, reported so the train/
    /// held-out gap is visible. A gap that widens as features are added is
    /// overfitting (task 8.8), not a feature signal.
    pub in_sample: f64,
    /// Accuracy of always predicting the most common training label, as the
    /// floor any real model must beat.
    pub majority_baseline: f64,
    pub by_format: Vec<Stratum>,
    pub by_duration: Vec<Stratum>,
    /// Label names, in the same order as [`Self::per_label`].
    pub label_names: Vec<String>,
    /// Per-label precision / recall / prevalence, so a weak label cannot hide
    /// behind the overall figure.
    pub per_label: Vec<LabelMetrics>,
}

impl EvalReport {
    /// Largest accuracy gap between any two strata with at least `min_n`
    /// samples. A wide gap means the model is reading provenance or duration
    /// rather than audio.
    pub fn max_gap(strata: &[Stratum], min_n: usize) -> Option<f64> {
        let considered: Vec<f64> = strata
            .iter()
            .filter(|s| s.n >= min_n)
            .map(|s| s.accuracy)
            .collect();
        if considered.len() < 2 {
            return None;
        }
        let max = considered.iter().cloned().fold(f64::MIN, f64::max);
        let min = considered.iter().cloned().fold(f64::MAX, f64::min);
        Some(max - min)
    }

    /// Print the report, always alongside its caveats, so a lower but
    /// trustworthy number is not misread as a regression.
    pub fn print(&self, heading: &str) {
        println!("\n{heading}");
        println!("  train / held-out: {} / {}", self.n_train, self.n_test);
        println!("  in-sample top-1:       {:>6.1}%", self.in_sample * 100.0);
        println!("  overall held-out top-1: {:>6.1}%", self.overall * 100.0);
        println!(
            "  train/held-out gap:    {:>6.1} pp",
            (self.in_sample - self.overall) * 100.0
        );
        println!(
            "  majority-label floor:   {:>6.1}%",
            self.majority_baseline * 100.0
        );

        println!("\n  By file format (divergence ⇒ model is reading provenance):");
        println!("  {:<12} {:>6} {:>10}", "Format", "n", "Accuracy");
        for stratum in &self.by_format {
            println!(
                "  {:<12} {:>6} {:>9.1}%",
                stratum.name,
                stratum.n,
                stratum.accuracy * 100.0
            );
        }
        if let Some(gap) = Self::max_gap(&self.by_format, 10) {
            println!("  max format gap: {:.1} pp", gap * 100.0);
        }

        println!("\n  By duration bucket (divergence ⇒ duration-dependent noise):");
        println!("  {:<12} {:>6} {:>10}", "Duration", "n", "Accuracy");
        for stratum in &self.by_duration {
            println!(
                "  {:<12} {:>6} {:>9.1}%",
                stratum.name,
                stratum.n,
                stratum.accuracy * 100.0
            );
        }
        if let Some(gap) = Self::max_gap(&self.by_duration, 10) {
            println!("  max duration gap: {:.1} pp", gap * 100.0);
        }

        println!("\n  Per label (recall is the headline; precision and the label's");
        println!("  chance baseline are shown so a weak label cannot hide):");
        println!("  {:<16} {:>6} {:>10} {:>10} {:>11} {:>11}", "Label", "n", "Precision", "Recall", "Baseline", "vs base");
        for m in &self.per_label {
            let flag = if m.recall - m.prevalence_baseline < 0.25 {
                "  <- weak"
            } else {
                ""
            };
            println!(
                "  {:<16} {:>6} {:>9.1}% {:>9.1}% {:>10.1}% {:>+9.1} pp{}",
                m.name,
                m.n_test_positive,
                m.precision * 100.0,
                m.recall * 100.0,
                m.prevalence_baseline * 100.0,
                (m.recall - m.prevalence_baseline) * 100.0,
                flag,
            );
        }
    }
}

/// Container format of a track path, lowercased; `unknown` when absent.
pub fn format_of_path(path: &str) -> String {
    std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_lowercase())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Duration buckets matching the coverage analysis in the proposal.
pub fn duration_bucket(duration_secs: Option<f64>) -> &'static str {
    match duration_secs {
        None => "unknown",
        Some(d) if d < 200.0 => "<200s",
        Some(d) if d < 400.0 => "200-400s",
        Some(d) if d < 600.0 => "400-600s",
        Some(d) if d < 900.0 => "600-900s",
        Some(_) => ">900s",
    }
}

/// Deterministic index-based hash, so the same sample ordering always yields
/// the same split.
fn split_hash(index: usize, seed: u64) -> u64 {
    let mut x = (index as u64).wrapping_add(seed).wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// Split samples into (train, test) deterministically.
pub fn deterministic_split<'a>(
    samples: &'a [EvalSample],
    holdout_fraction: f64,
    seed: u64,
) -> (Vec<&'a EvalSample>, Vec<&'a EvalSample>) {
    let mut ordered: Vec<(u64, &EvalSample)> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| (split_hash(i, seed), s))
        .collect();
    ordered.sort_by_key(|(h, _)| *h);

    let n_test = ((samples.len() as f64) * holdout_fraction).round() as usize;
    let n_test = n_test.min(samples.len());

    let test: Vec<&EvalSample> = ordered[..n_test].iter().map(|(_, s)| *s).collect();
    let train: Vec<&EvalSample> = ordered[n_test..].iter().map(|(_, s)| *s).collect();
    (train, test)
}

fn stack(
    samples: &[&EvalSample],
    num_labels: usize,
    standardizer: &FeatureStandardizer,
    device: &Device,
) -> Result<(Tensor, Tensor)> {
    let n = samples.len();
    if n == 0 {
        bail!("Cannot build a tensor from zero samples");
    }

    let rows: Vec<Vec<f32>> = samples
        .iter()
        .map(|s| build_feature_vector(&s.embedding, s.computed.as_ref(), standardizer))
        .collect();
    let feature_dim = rows[0].len();

    let features: Vec<f32> = rows.into_iter().flatten().collect();
    let labels: Vec<f32> = samples.iter().flat_map(|s| s.labels.clone()).collect();

    Ok((
        Tensor::from_vec(features, &[n, feature_dim], device)?,
        Tensor::from_vec(labels, &[n, num_labels], device)?,
    ))
}

/// Fit standardization statistics on a training split.
///
/// Tracks with no analysis row contribute nothing: an absent record is not a
/// data point, and counting it would be imputation by another route.
pub fn fit_standardizer(
    train: &[&EvalSample],
    groups: &[FeatureGroup],
) -> FeatureStandardizer {
    let training: Vec<AudioFeatures> = train
        .iter()
        .filter_map(|s| s.computed.clone())
        .collect();
    FeatureStandardizer::fit(groups, &training)
}

/// Top-1 accuracy: a prediction counts as correct when the highest-scoring
/// label is one of the sample's true labels.
fn top1_accuracy(probs: &[Vec<f32>], samples: &[&EvalSample]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let correct = probs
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

fn stratified(
    probs: &[Vec<f32>],
    samples: &[&EvalSample],
    key: impl Fn(&EvalSample) -> String,
) -> Vec<Stratum> {
    let mut groups: HashMap<String, (Vec<Vec<f32>>, Vec<&EvalSample>)> = HashMap::new();
    for (row, sample) in probs.iter().zip(samples.iter()) {
        let entry = groups.entry(key(sample)).or_default();
        entry.0.push(row.clone());
        entry.1.push(*sample);
    }

    let mut strata: Vec<Stratum> = groups
        .into_iter()
        .map(|(name, (rows, members))| Stratum {
            name,
            n: members.len(),
            accuracy: top1_accuracy(&rows, &members),
        })
        .collect();
    strata.sort_by(|a, b| a.name.cmp(&b.name));
    strata
}

/// Per-label metrics at the 0.5 decision threshold, in label order.
///
/// The chance baseline is the label's prevalence in the labeled set — the
/// fraction of all labeled tracks (train and held-out together) carrying the
/// label. That is the recall a predictor that guessed "positive" exactly in
/// proportion to the label's frequency would achieve, and it is what the
/// proposal's figures quote (LYRICAL: 81 of 917, or 8.8%). Reporting measured
/// recall against it is what turns "beats chance" from a slogan into a number
/// — and what lets the readiness gate reject a label that beats chance
/// (LYRICAL: 17.8% recall vs 8.8% prevalence) but is still not useful.
fn per_label_metrics(
    probs: &[Vec<f32>],
    test: &[&EvalSample],
    train: &[&EvalSample],
    label_names: &[String],
) -> (Vec<String>, Vec<LabelMetrics>) {
    let n_labels = label_names.len();
    let n_test = test.len();
    let n_labeled = train.len() + test.len();
    if n_test == 0 {
        return (label_names.to_vec(), Vec::new());
    }

    let mut metrics = Vec::with_capacity(n_labels);
    for i in 0..n_labels {
        let mut tp = 0usize;
        let mut fp = 0usize;
        let mut fn_count = 0usize;
        let mut tn = 0usize;
        let mut n_test_positive = 0usize;

        for (row, sample) in probs.iter().zip(test.iter()) {
            let true_pos = sample.labels.get(i).copied().unwrap_or(0.0) >= 0.5;
            let pred_pos = row.get(i).copied().unwrap_or(0.0) >= 0.5;
            if true_pos {
                n_test_positive += 1;
            }
            match (true_pos, pred_pos) {
                (true, true) => tp += 1,
                (false, true) => fp += 1,
                (true, false) => fn_count += 1,
                (false, false) => tn += 1,
            }
        }

        let n_train_positive = train
            .iter()
            .filter(|s| s.labels.get(i).copied().unwrap_or(0.0) >= 0.5)
            .count();

        let precision = if tp + fp > 0 {
            tp as f64 / (tp + fp) as f64
        } else {
            0.0
        };
        let recall = if tp + fn_count > 0 {
            tp as f64 / (tp + fn_count) as f64
        } else {
            0.0
        };

        // Prevalence over the labeled set, not just the held-out slice: the
        // baseline is a property of the library, and the held-out slice's
        // prevalence is a noisier estimate of the same quantity.
        let prevalence_baseline = if n_labeled > 0 {
            (n_train_positive + n_test_positive) as f64 / n_labeled as f64
        } else {
            0.0
        };

        metrics.push(LabelMetrics {
            name: label_names[i].clone(),
            n_train_positive,
            n_test_positive,
            accuracy: (tp + tn) as f64 / n_test as f64,
            precision,
            recall,
            prevalence_baseline,
        });
    }

    (label_names.to_vec(), metrics)
}

/// Train on a deterministic split of `samples` and evaluate on the held-out
/// remainder, overall and stratified by format and duration.
///
/// Uses [`SPLIT_SEED`], so every run reports the same partition and
/// before/after numbers stay comparable. To compare two *feature
/// constructions* against each other, prefer [`train_and_evaluate_seeded`]
/// over several seeds: on a held-out set this size a few percentage points is
/// within split luck, and a single partition cannot show that.
pub fn train_and_evaluate(
    samples: &[EvalSample],
    num_labels: usize,
    label_names: &[String],
    groups: &[FeatureGroup],
    epochs: usize,
    learning_rate: f64,
    device: &Device,
) -> Result<EvalReport> {
    train_and_evaluate_seeded(
        samples,
        num_labels,
        label_names,
        groups,
        epochs,
        learning_rate,
        device,
        SPLIT_SEED,
    )
}

/// As [`train_and_evaluate`], but over an explicit split seed.
///
/// Two calls sharing a seed evaluate on exactly the same held-out tracks, so
/// feature constructions can be compared like for like; varying the seed
/// exposes how much of a difference between them is split luck.
pub fn train_and_evaluate_seeded(
    samples: &[EvalSample],
    num_labels: usize,
    label_names: &[String],
    groups: &[FeatureGroup],
    epochs: usize,
    learning_rate: f64,
    device: &Device,
    split_seed: u64,
) -> Result<EvalReport> {
    let (report, _, _) = train_and_evaluate_detailed(
        samples,
        num_labels,
        label_names,
        groups,
        epochs,
        learning_rate,
        device,
        split_seed,
        DEFAULT_WEIGHT_DECAY,
    )?;
    Ok(report)
}

/// As [`train_and_evaluate_seeded`], but also returns the held-out predictions
/// and the samples they were made on.
///
/// The report is sufficient for the headline numbers, but the success criteria
/// of the change this serves exclude LYRICAL (a non-goal), which cannot be
/// expressed from the report alone: judging an in-scope track by whether its
/// top prediction is one of its in-scope labels needs the raw predictions.
pub fn train_and_evaluate_detailed<'a>(
    samples: &'a [EvalSample],
    num_labels: usize,
    label_names: &[String],
    groups: &[FeatureGroup],
    epochs: usize,
    learning_rate: f64,
    device: &Device,
    split_seed: u64,
    weight_decay: f64,
) -> Result<(EvalReport, Vec<Vec<f32>>, Vec<&'a EvalSample>)> {
    if samples.len() < 5 {
        bail!(
            "Need at least 5 labeled samples to evaluate a held-out split, got {}",
            samples.len()
        );
    }

    let (train, test) = deterministic_split(samples, HOLDOUT_FRACTION, split_seed);
    train_and_evaluate_split(
        &train, &test, num_labels, label_names, groups, epochs, learning_rate, weight_decay, device,
    )
}

/// Train and evaluate on an explicit train/test partition of the samples.
///
/// The deterministic-split entry points above exist for reproducible,
/// seed-averaged measurements. This one exists for the final-accuracy report
/// (task 10.3), which must be measured on the *same* partition as the reference
/// baseline — the stored `holdout` table from `eliminate-feature-confounds` —
/// rather than on a freshly hashed split, so the two numbers are comparable.
pub fn train_and_evaluate_split<'a>(
    train: &[&'a EvalSample],
    test: &[&'a EvalSample],
    num_labels: usize,
    label_names: &[String],
    groups: &[FeatureGroup],
    epochs: usize,
    learning_rate: f64,
    weight_decay: f64,
    device: &Device,
) -> Result<(EvalReport, Vec<Vec<f32>>, Vec<&'a EvalSample>)> {
    if train.len() < 5 {
        bail!(
            "Need at least 5 training samples to evaluate a held-out split, got {}",
            train.len()
        );
    }
    if test.is_empty() {
        bail!("Held-out split is empty");
    }

    // Fit after the split, on the training half only (D5). The held-out
    // tracks' distribution must not reach the transform any more than it
    // reaches the weights.
    let standardizer = fit_standardizer(train, groups);

    let (train_features, train_labels) = stack(train, num_labels, &standardizer, device)?;
    let classifier =
        MultiLabelClassifier::new(train_features.dims()[1], num_labels, device)?;
    classifier.train(&train_features, &train_labels, epochs, learning_rate, weight_decay)?;

    // In-sample top-1, so the train/held-out gap is visible and overfitting
    // (task 8.8) is not mistaken for a feature gain.
    let train_probs = classifier.predict(&train_features)?;
    let train_flat = train_probs.flatten_all()?.to_vec1::<f32>()?;
    let train_rows: Vec<Vec<f32>> = train_flat.chunks(num_labels).map(|c| c.to_vec()).collect();
    let in_sample = top1_accuracy(&train_rows, train);

    let (test_features, _) = stack(test, num_labels, &standardizer, device)?;
    let probs = classifier.predict(&test_features)?;
    let flat = probs.flatten_all()?.to_vec1::<f32>()?;
    let rows: Vec<Vec<f32>> = flat.chunks(num_labels).map(|c| c.to_vec()).collect();

    // Majority-label floor, computed from the training split only.
    let mut counts = vec![0usize; num_labels];
    for sample in train {
        for (i, v) in sample.labels.iter().enumerate() {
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
    let majority_baseline = test
        .iter()
        .filter(|s| s.labels.get(majority).copied().unwrap_or(0.0) >= 0.5)
        .count() as f64
        / test.len() as f64;

    let (label_names_out, per_label) = per_label_metrics(&rows, test, train, label_names);

    Ok((
        EvalReport {
            n_train: train.len(),
            n_test: test.len(),
            overall: top1_accuracy(&rows, test),
            in_sample,
            majority_baseline,
            by_format: stratified(&rows, test, |s| s.format.clone()),
            by_duration: stratified(&rows, test, |s| duration_bucket(s.duration_secs).to_string()),
            label_names: label_names_out,
            per_label,
        },
        rows,
        test.to_vec(),
    ))
}

/// Metadata-availability bits: `has_bpm`, `has_key`, `has_genre`.
///
/// These are *not* model features. They exist so the leak test can train a
/// classifier on nothing but tag availability and check that such a model
/// cannot beat the base rate — if it can, availability is label-correlated in
/// the library, and any feature carrying it would be a shortcut.
pub fn availability_bits(bpm: Option<f64>, key: Option<&str>, genre: Option<&str>) -> Vec<f32> {
    vec![
        if bpm.is_some() { 1.0 } else { 0.0 },
        if key.is_some() { 1.0 } else { 0.0 },
        if genre.is_some() { 1.0 } else { 0.0 },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(i: usize, format: &str, duration: f64) -> EvalSample {
        EvalSample {
            embedding: vec![i as f32; 4],
            computed: None,
            labels: vec![1.0, 0.0],
            format: format.to_string(),
            duration_secs: Some(duration),
        }
    }

    #[test]
    fn split_is_deterministic_and_disjoint() {
        let samples: Vec<EvalSample> = (0..100).map(|i| sample(i, "mp3", 300.0)).collect();

        let (train_a, test_a) = deterministic_split(&samples, 0.2, SPLIT_SEED);
        let (train_b, test_b) = deterministic_split(&samples, 0.2, SPLIT_SEED);

        assert_eq!(test_a.len(), 20);
        assert_eq!(train_a.len(), 80);

        let ids = |v: &Vec<&EvalSample>| v.iter().map(|s| s.embedding[0] as i32).collect::<Vec<_>>();
        assert_eq!(ids(&test_a), ids(&test_b), "split must be reproducible");
        assert_eq!(ids(&train_a), ids(&train_b));

        for t in ids(&test_a) {
            assert!(!ids(&train_a).contains(&t), "splits must be disjoint");
        }
    }

    #[test]
    fn a_different_seed_selects_a_different_partition() {
        let samples: Vec<EvalSample> = (0..100).map(|i| sample(i, "mp3", 300.0)).collect();

        let (_, test_default) = deterministic_split(&samples, 0.2, SPLIT_SEED);
        let (_, test_other) = deterministic_split(&samples, 0.2, SPLIT_SEED ^ 1);

        let ids = |v: &Vec<&EvalSample>| v.iter().map(|s| s.embedding[0] as i32).collect::<Vec<_>>();
        assert_eq!(test_default.len(), test_other.len());
        assert_ne!(
            ids(&test_default),
            ids(&test_other),
            "varying the seed must vary the held-out set, or seeded evaluation \
             cannot separate a real effect from split luck"
        );
    }

    #[test]
    fn duration_buckets_match_the_coverage_analysis() {
        assert_eq!(duration_bucket(Some(110.0)), "<200s");
        assert_eq!(duration_bucket(Some(300.0)), "200-400s");
        assert_eq!(duration_bucket(Some(500.0)), "400-600s");
        assert_eq!(duration_bucket(Some(700.0)), "600-900s");
        assert_eq!(duration_bucket(Some(4294.0)), ">900s");
        assert_eq!(duration_bucket(None), "unknown");
    }

    #[test]
    fn format_comes_from_the_extension() {
        assert_eq!(format_of_path("/music/a.MP3"), "mp3");
        assert_eq!(format_of_path("/music/b.m4a"), "m4a");
        assert_eq!(format_of_path("/music/none"), "unknown");
    }

    #[test]
    fn availability_bits_track_presence_only() {
        assert_eq!(availability_bits(Some(128.0), Some("Am"), Some("House")), vec![1.0, 1.0, 1.0]);
        assert_eq!(availability_bits(None, None, None), vec![0.0, 0.0, 0.0]);
    }

    /// The chance baseline must be the label's prevalence over the whole
    /// labeled set (task 2.1): LYRICAL on 81 of 917 tracks reads 8.8%, not the
    /// held-out slice's noisier estimate.
    #[test]
    fn per_label_baseline_is_prevalence_in_the_labeled_set() {
        let names = vec!["LYRICAL".to_string()];
        let n = 917;
        let n_positive = 81;

        let samples: Vec<EvalSample> = (0..n)
            .map(|i| EvalSample {
                embedding: vec![0.0; 4],
                computed: None,
                labels: vec![if i < n_positive { 1.0 } else { 0.0 }],
                format: "mp3".to_string(),
                duration_secs: Some(300.0),
            })
            .collect();
        let test: Vec<&EvalSample> = samples.iter().collect();
        let train: Vec<&EvalSample> = Vec::new();

        // A predictor that guesses negative everywhere scores zero recall; the
        // baseline still reports the label's prevalence.
        let probs: Vec<Vec<f32>> = samples.iter().map(|_| vec![0.0]).collect();
        let (_, metrics) = per_label_metrics(&probs, &test, &train, &names);
        assert_eq!(metrics.len(), 1);
        assert!(
            (metrics[0].prevalence_baseline - 81.0 / 917.0).abs() < 1e-9,
            "baseline was {}",
            metrics[0].prevalence_baseline
        );
        assert_eq!(metrics[0].n_test_positive, n_positive);
    }

    /// Precision, recall and accuracy must follow their textbook definitions at
    /// the 0.5 threshold, so a weak label is reported honestly rather than
    /// buried in the overall top-1.
    #[test]
    fn per_label_metrics_follow_the_confusion_matrix() {
        let names = vec!["A".to_string()];
        // True labels: positive, positive, negative, negative.
        let samples: Vec<EvalSample> = vec![
            EvalSample { embedding: vec![0.0; 4], computed: None, labels: vec![1.0], format: "mp3".into(), duration_secs: Some(1.0) },
            EvalSample { embedding: vec![0.0; 4], computed: None, labels: vec![1.0], format: "mp3".into(), duration_secs: Some(1.0) },
            EvalSample { embedding: vec![0.0; 4], computed: None, labels: vec![0.0], format: "mp3".into(), duration_secs: Some(1.0) },
            EvalSample { embedding: vec![0.0; 4], computed: None, labels: vec![0.0], format: "mp3".into(), duration_secs: Some(1.0) },
        ];
        let test: Vec<&EvalSample> = samples.iter().collect();
        let train: Vec<&EvalSample> = Vec::new();
        // Predictions: TP, FN, FP, TN.
        let probs = vec![vec![0.9], vec![0.1], vec![0.9], vec![0.1]];

        let (_, metrics) = per_label_metrics(&probs, &test, &train, &names);
        assert_eq!(metrics[0].recall, 0.5); // 1 TP / 2 positives
        assert_eq!(metrics[0].precision, 0.5); // 1 TP / 2 predicted
        assert_eq!(metrics[0].accuracy, 0.5); // (1 TP + 1 TN) / 4
        assert_eq!(metrics[0].prevalence_baseline, 0.5); // 2 of 4 labeled
    }
}

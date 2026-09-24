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

use crate::classifier::MultiLabelClassifier;

/// Fraction of labeled samples held out from training for evaluation.
pub const HOLDOUT_FRACTION: f64 = 0.2;

/// Fixed seed so the held-out split is reproducible across runs, and so
/// before/after accuracy numbers are measured on the same partition.
pub const SPLIT_SEED: u64 = 0x5EED_2026;

/// One labeled example, plus the confounding variables to stratify by.
#[derive(Debug, Clone)]
pub struct EvalSample {
    /// Audio-derived feature vector (the CLAP embedding).
    pub features: Vec<f32>,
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

/// A full held-out evaluation.
#[derive(Debug, Clone)]
pub struct EvalReport {
    pub n_train: usize,
    pub n_test: usize,
    /// Held-out top-1 accuracy over the whole test set.
    pub overall: f64,
    /// Accuracy of always predicting the most common training label, as the
    /// floor any real model must beat.
    pub majority_baseline: f64,
    pub by_format: Vec<Stratum>,
    pub by_duration: Vec<Stratum>,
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
        println!("  overall held-out top-1: {:>6.1}%", self.overall * 100.0);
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

fn stack(samples: &[&EvalSample], num_labels: usize, device: &Device) -> Result<(Tensor, Tensor)> {
    let n = samples.len();
    if n == 0 {
        bail!("Cannot build a tensor from zero samples");
    }
    let feature_dim = samples[0].features.len();

    let features: Vec<f32> = samples.iter().flat_map(|s| s.features.clone()).collect();
    let labels: Vec<f32> = samples.iter().flat_map(|s| s.labels.clone()).collect();

    Ok((
        Tensor::from_vec(features, &[n, feature_dim], device)?,
        Tensor::from_vec(labels, &[n, num_labels], device)?,
    ))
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
    epochs: usize,
    learning_rate: f64,
    device: &Device,
) -> Result<EvalReport> {
    train_and_evaluate_seeded(samples, num_labels, epochs, learning_rate, device, SPLIT_SEED)
}

/// As [`train_and_evaluate`], but over an explicit split seed.
///
/// Two calls sharing a seed evaluate on exactly the same held-out tracks, so
/// feature constructions can be compared like for like; varying the seed
/// exposes how much of a difference between them is split luck.
pub fn train_and_evaluate_seeded(
    samples: &[EvalSample],
    num_labels: usize,
    epochs: usize,
    learning_rate: f64,
    device: &Device,
    split_seed: u64,
) -> Result<EvalReport> {
    if samples.len() < 5 {
        bail!(
            "Need at least 5 labeled samples to evaluate a held-out split, got {}",
            samples.len()
        );
    }

    let (train, test) = deterministic_split(samples, HOLDOUT_FRACTION, split_seed);
    if test.is_empty() {
        bail!("Held-out split is empty");
    }

    let (train_features, train_labels) = stack(&train, num_labels, device)?;
    let classifier = MultiLabelClassifier::new(num_labels, device)?;
    classifier.train(&train_features, &train_labels, epochs, learning_rate)?;

    let (test_features, _) = stack(&test, num_labels, device)?;
    let probs = classifier.predict(&test_features)?;
    let flat = probs.flatten_all()?.to_vec1::<f32>()?;
    let rows: Vec<Vec<f32>> = flat.chunks(num_labels).map(|c| c.to_vec()).collect();

    // Majority-label floor, computed from the training split only.
    let mut counts = vec![0usize; num_labels];
    for sample in &train {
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

    Ok(EvalReport {
        n_train: train.len(),
        n_test: test.len(),
        overall: top1_accuracy(&rows, &test),
        majority_baseline,
        by_format: stratified(&rows, &test, |s| s.format.clone()),
        by_duration: stratified(&rows, &test, |s| duration_bucket(s.duration_secs).to_string()),
    })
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
            features: vec![i as f32; 4],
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

        let ids = |v: &Vec<&EvalSample>| v.iter().map(|s| s.features[0] as i32).collect::<Vec<_>>();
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

        let ids = |v: &Vec<&EvalSample>| v.iter().map(|s| s.features[0] as i32).collect::<Vec<_>>();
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
}

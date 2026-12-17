//! Per-label readiness: measuring whether a label is fit for prediction.
//!
//! A single overall accuracy figure hides a weak label: FLOWING's 60%
//! prevalence dominates an 82.4% overall number while LYRICAL sits at 17.8%.
//! Everything here exists to make the weak label impossible to hide, and to
//! answer the question that saves labeling effort: *how many examples does a
//! label need, and does more data even help?*
//!
//! The module is layered:
//!
//! * [`separability`] — a training-free statistic over stored embeddings that
//!   says whether a label is expressible in the current feature space at all.
//! * [`learning_curve`] — held-out performance against example count, with
//!   only the label under test subsampled, so the curve answers the user's
//!   actual question ("what if LYRICAL had more examples?") instead of the
//!   unrelated one ("what if the library were smaller?").
//! * [`ReadinessBar`] — the three-part usefulness bar a verdict is measured
//!   against: accuracy margin above the label's own prevalence, a minimum
//!   example count, and a separability floor.
//! * [`evaluate_readiness`] — the whole measurement, producing per-label
//!   verdicts, calibrated thresholds and learning-curve evidence in one pass.
//!
//! The measurement functions are pure over their inputs: the only randomness
//! is the deterministic [`XorShift64`] seeded from the split seed, so two runs
//! over the same library reproduce the same verdicts.

use anyhow::Result;
use candle_core::Device;
use serde::{Deserialize, Serialize};

use crate::catalog::TrackId;
use crate::embedding::encoder::{centroid, cosine_similarity};
use crate::infra::config::ReadinessConfig;
use crate::infra::progress::Progress;
use crate::modeling::evaluation::{
    EvalReport, EvalSample, Evaluation, HOLDOUT_FRACTION, TrainingSettings, deterministic_split,
    train_and_evaluate_split,
};
use crate::modeling::featurization::FeatureGroup;

/// Default learning-curve schedule, as fractions of the label's example count.
///
/// Five points from an eighth of the examples up to all of them. More points
/// would resolve the knee better; these keep a `curria train` readiness pass
/// bounded while still distinguishing "climbing" from "flat".
pub const DEFAULT_SCHEDULE_FRACTIONS: &[f64] = &[0.125, 0.25, 0.5, 0.75, 1.0];

/// Default number of random draws per curve point.
///
/// A small-N curve point is noisy, so each point is an average over draws and
/// reported with a dispersion figure rather than as a single number.
pub const DEFAULT_CURVE_DRAWS: usize = 5;

/// How finely to measure each label's learning curve. Curves are nearly all of
/// a readiness measurement's cost: one fit per label, point and draw.
#[derive(Debug, Clone, Copy)]
pub struct CurvePlan<'a> {
    /// Points, as fractions of the label's example count.
    pub fractions: &'a [f64],
    /// Random draws averaged at each point.
    pub draws: usize,
}

impl Default for CurvePlan<'_> {
    fn default() -> Self {
        Self {
            fractions: DEFAULT_SCHEDULE_FRACTIONS,
            draws: DEFAULT_CURVE_DRAWS,
        }
    }
}

/// The three-part readiness bar.
///
/// The values are proposed defaults, not derived quantities: "useful" is a
/// judgement the user makes, and every field here is overridable so that
/// judgement can be exercised (design Open Question 1).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ReadinessBar {
    /// Minimum held-out recall minus the label's own prevalence baseline, as a
    /// fraction. A label must clear its chance baseline by this much to be
    /// useful, not merely beat chance (design D2).
    pub accuracy_margin: f64,
    /// Minimum held-out precision at the calibrated threshold. Recall alone is
    /// gamed by a label that always fires; this closes that hole.
    pub min_precision: f64,
    /// Minimum number of labeled examples. The learning curve may show that a
    /// larger count is needed; this is the floor below which no measurement is
    /// trusted.
    pub min_examples: usize,
    /// Minimum separability score in `[0, 1]` (see [`Separability::score`]).
    pub separability_floor: f64,
}

impl Default for ReadinessBar {
    fn default() -> Self {
        Self {
            // 25 pp of recall above prevalence. LYRICAL's 17.8% recall over its
            // 8.8% baseline clears only ~9 pp, so this rejects it; FLOWING's
            // 92.0% over 60.3% clears ~32 pp.
            accuracy_margin: 0.25,
            min_precision: 0.50,
            min_examples: 50,
            separability_floor: 0.50,
        }
    }
}

impl From<&ReadinessConfig> for ReadinessBar {
    /// The effective bar: configured values layered over the defaults, with
    /// the config's percentage units converted to fractions.
    fn from(config: &ReadinessConfig) -> Self {
        let d = ReadinessBar::default();
        ReadinessBar {
            accuracy_margin: config
                .accuracy_margin_pp
                .map(|pp| pp / 100.0)
                .unwrap_or(d.accuracy_margin),
            min_precision: config
                .min_precision
                .map(|p| p / 100.0)
                .unwrap_or(d.min_precision),
            min_examples: config.min_examples.unwrap_or(d.min_examples),
            separability_floor: config.separability_floor.unwrap_or(d.separability_floor),
        }
    }
}

/// Training-free separability of one label's examples, computed directly from
/// stored embeddings (design D3).
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Separability {
    /// Leave-one-out nearest-neighbour agreement in `[0, 1]`: the fraction of
    /// the label's positive examples whose nearest neighbour (among all other
    /// clear examples) is also positive for this label.
    pub loo_agreement: f64,
    /// Centroid margin relative to within-label spread: the distance from the
    /// label's centroid to the nearest other-label centroid, divided by the
    /// label's own spread. Larger means more cleanly separated.
    pub centroid_margin: f64,
}

impl Separability {
    /// A single score in `[0, 1]` combining the two statistics, higher is
    /// better separated. The margin is unbounded, so it is folded through
    /// `x / (1 + x)` before averaging with the agreement.
    pub fn score(&self) -> f64 {
        let margin = self.centroid_margin / (1.0 + self.centroid_margin);
        (self.loo_agreement + margin) / 2.0
    }
}

/// One point on a learning curve.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurvePoint {
    /// Number of the label's positive examples used in training at this point.
    pub n: usize,
    /// Mean held-out recall across the random draws.
    pub mean_recall: f64,
    /// Mean held-out precision across the random draws.
    pub mean_precision: f64,
    /// Standard deviation of recall across draws — the dispersion figure that
    /// stops a noisy single draw from being read as a fact.
    pub dispersion: f64,
}

/// A full per-label learning curve.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LearningCurve {
    pub label_index: usize,
    pub label: String,
    /// The label's prevalence over the whole labeled set, against which every
    /// recall on the curve is judged.
    pub prevalence_baseline: f64,
    /// Positive examples in the held-out set (never subsampled).
    pub test_n_positive: usize,
    pub points: Vec<CurvePoint>,
}

/// What the tail of a learning curve says about adding more examples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trend {
    /// The last step is a clear improvement beyond the dispersion of the
    /// previous point: more examples are expected to help.
    StillClimbing,
    /// The curve has flattened (or clearly turned down): more examples are not
    /// expected to help.
    Plateaued,
    /// The dispersion between neighbouring points exceeds the difference
    /// between them, so flat and climbing cannot be told apart.
    Inconclusive,
}

/// What a full check's learning curve found for a label, and when.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveFindings {
    pub trend: Trend,
    /// Smallest measured example count at which the bar was met, if any.
    pub sufficient_count: Option<usize>,
    pub measured_at: String,
}

/// A stored per-label readiness verdict.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReadinessVerdict {
    pub label: String,
    pub ready: bool,
    /// Human-readable list of the criteria this label failed, empty when ready.
    pub failed_criteria: Vec<String>,
    /// Labeled examples of this label in the library at measurement time.
    pub n_examples: usize,
    /// Total labeled tracks at measurement time (the library composition).
    pub n_labeled: usize,
    /// Prevalence of the label over the labeled set at measurement time.
    pub prevalence_baseline: f64,
    /// Held-out recall at the calibrated threshold.
    pub recall: f64,
    /// Held-out precision at the calibrated threshold.
    pub precision: f64,
    pub separability: Separability,
    /// Calibrated decision threshold for this label.
    pub threshold: f64,
    /// What the learning curve says about adding examples. `None` when no
    /// curve was measured.
    pub trend: Option<Trend>,
    /// Smallest measured example count at which the bar was met, if any.
    pub sufficient_count: Option<usize>,
}

/// The product of a readiness measurement run.
pub struct ReadinessReport {
    /// The held-out evaluation the verdicts were derived from, for printing.
    pub report: EvalReport,
    /// One verdict per label, in label order.
    pub verdicts: Vec<ReadinessVerdict>,
    /// Calibrated decision threshold per label, in label order.
    pub thresholds: Vec<f64>,
    /// Learning-curve evidence per label, in label order. Empty when curves
    /// were not measured.
    pub curves: Vec<LearningCurve>,
}

/// A deterministic xorshift64, so learning-curve resamples are reproducible
/// without pulling in a `rand` dependency for one shuffle.
struct XorShift64(u64);

impl XorShift64 {
    fn new(seed: u64) -> Self {
        // A zero seed degenerates (xorshift of 0 is 0); mix it away.
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// `k` distinct indices drawn from `0..total`, deterministically from `seed`.
fn sample_without_replacement(seed: u64, total: usize, k: usize) -> Vec<usize> {
    let k = k.min(total);
    let mut rng = XorShift64::new(seed);
    let mut indices: Vec<usize> = (0..total).collect();
    for i in 0..k {
        let j = i + (rng.next_u64() as usize % (total - i));
        indices.swap(i, j);
    }
    indices.truncate(k);
    indices
}

/// Per-label separability over the stored embeddings.
///
/// Measured on CLAP alone: it answers "which tracks are similar?" better than
/// MuQ does. Returns one [`Separability`] per label, each over the samples
/// that are a clear example of it. A label with fewer than two positive
/// examples has no measurable spread and reads as zero.
pub fn separability(samples: &[EvalSample]) -> Vec<Separability> {
    let num_labels = samples.first().map_or(0, |s| s.roles.len());
    let mut out = Vec::with_capacity(num_labels);

    for label in 0..num_labels {
        let positives = positive_embeddings(samples, label);
        let clear: Vec<&EvalSample> = samples.iter().filter(|s| s.is_clear(label)).collect();

        if positives.len() < 2 {
            out.push(Separability {
                loo_agreement: 0.0,
                centroid_margin: 0.0,
            });
            continue;
        }

        // Leave-one-out nearest-neighbour agreement: for each positive, is its
        // nearest neighbour among all other examples also positive?
        let mut agreement = 0usize;
        for sample in clear.iter().filter(|s| s.is_positive(label)) {
            let nearest = clear
                .iter()
                .filter(|other| !std::ptr::eq(**other, *sample))
                .map(|other| (cosine_similarity(&sample.clap, &other.clap), other))
                .max_by(|a, b| a.0.total_cmp(&b.0));
            agreement += usize::from(nearest.is_some_and(|(_, other)| other.is_positive(label)));
        }
        let loo_agreement = agreement as f64 / positives.len() as f64;

        let label_centroid = centroid(&positives);

        // Within-label spread: mean cosine distance from the centroid.
        let within_spread = positives
            .iter()
            .map(|p| 1.0 - cosine_similarity(&label_centroid, p) as f64)
            .sum::<f64>()
            / positives.len() as f64;

        // Nearest other-label centroid.
        let mut min_other = f64::INFINITY;
        for other in 0..num_labels {
            if other == label {
                continue;
            }
            let other_positives = positive_embeddings(samples, other);
            if other_positives.is_empty() {
                continue;
            }
            let other_centroid = centroid(&other_positives);
            let distance = 1.0 - cosine_similarity(&label_centroid, &other_centroid) as f64;
            min_other = min_other.min(distance);
        }

        let centroid_margin = if min_other.is_finite() {
            min_other / within_spread.max(1e-6)
        } else {
            0.0
        };

        out.push(Separability {
            loo_agreement,
            centroid_margin,
        });
    }

    out
}

fn positive_embeddings(samples: &[EvalSample], label: usize) -> Vec<Vec<f32>> {
    samples
        .iter()
        .filter(|s| s.is_positive(label))
        .map(|s| s.clap.clone())
        .collect()
}

/// Turn a fractional schedule into absolute example counts for a label with
/// `n_positives` examples.
pub fn absolute_schedule(n_positives: usize, fractions: &[f64]) -> Vec<usize> {
    let mut counts: Vec<usize> = fractions
        .iter()
        .map(|f| ((*f) * n_positives as f64).round() as usize)
        .filter(|&n| n >= 1)
        .collect();
    counts.sort_unstable();
    counts.dedup();
    counts
}

/// Measure a label's learning curve.
///
/// This subsamples **only the label under test's positive examples**, holding
/// every other label's training examples fixed (design D1), and evaluates every
/// point against the same, never-subsampled held-out set.
#[allow(clippy::too_many_arguments)]
pub fn learning_curve(
    samples: &[EvalSample],
    label_index: usize,
    label_names: &[String],
    groups: &[FeatureGroup],
    epochs: usize,
    learning_rate: f64,
    weight_decay: f64,
    device: &Device,
    split_seed: u64,
    schedule: &[usize],
    draws: usize,
    progress: &dyn Progress,
) -> Result<LearningCurve> {
    let (train, test) = deterministic_split(samples, HOLDOUT_FRACTION, split_seed);

    let positives: Vec<&EvalSample> = train
        .iter()
        .copied()
        .filter(|s| s.is_positive(label_index))
        .collect();
    let others: Vec<&EvalSample> = train
        .iter()
        .copied()
        .filter(|s| !s.is_positive(label_index))
        .collect();

    let n_test_positive = test.iter().filter(|s| s.is_positive(label_index)).count();
    let n_clear = samples.iter().filter(|s| s.is_clear(label_index)).count();
    let prevalence_baseline = if n_clear > 0 {
        (positives.len() + n_test_positive) as f64 / n_clear as f64
    } else {
        0.0
    };

    let mut points = Vec::new();
    for &n in schedule {
        let n = n.min(positives.len());
        if n == 0 || test.is_empty() || others.len() + n < 5 {
            continue;
        }

        let mut recalls = Vec::with_capacity(draws);
        let mut precisions = Vec::with_capacity(draws);
        for draw in 0..draws {
            let seed = split_seed
                ^ (label_index as u64 + 1)
                ^ (draw as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let chosen = sample_without_replacement(seed, positives.len(), n);

            let mut train_set: Vec<&EvalSample> = others.clone();
            for idx in chosen {
                train_set.push(positives[idx]);
            }

            let settings = TrainingSettings {
                epochs,
                learning_rate,
                weight_decay,
            };
            let report = train_and_evaluate_split(
                &train_set,
                &test,
                label_names,
                groups,
                settings,
                device,
                progress,
            )?
            .report;

            match report.per_label.get(label_index) {
                Some(m) => {
                    recalls.push(m.recall);
                    precisions.push(m.precision);
                }
                None => {
                    recalls.push(0.0);
                    precisions.push(0.0);
                }
            }
        }

        let mean_recall = recalls.iter().sum::<f64>() / recalls.len() as f64;
        let mean_precision = precisions.iter().sum::<f64>() / precisions.len() as f64;
        let variance = recalls
            .iter()
            .map(|r| (r - mean_recall).powi(2))
            .sum::<f64>()
            / recalls.len() as f64;

        points.push(CurvePoint {
            n,
            mean_recall,
            mean_precision,
            dispersion: variance.sqrt(),
        });
    }

    points.sort_by_key(|p| p.n);
    Ok(LearningCurve {
        label_index,
        label: label_names[label_index].clone(),
        prevalence_baseline,
        test_n_positive: n_test_positive,
        points,
    })
}

/// Classify the tail of a learning curve into still-climbing / plateaued /
/// inconclusive.
///
/// The last two points decide. Their `noise` is the combined dispersion: if the
/// difference between them is smaller than that, the two readings cannot be
/// told apart.
///
/// * A clear rise beyond noise means still climbing.
/// * A clear fall beyond noise means it has stopped rising (a plateau).
/// * A difference inside the noise band is inconclusive **unless** the step
///   before it was a clear rise that has now flattened out — the classic
///   plateau signature, reported as a plateau rather than a shrug.
pub fn detect_trend(points: &[CurvePoint]) -> Trend {
    if points.len() < 2 {
        return Trend::Inconclusive;
    }
    let n = points.len();
    let last = &points[n - 1];
    let prev = &points[n - 2];
    let noise = (last.dispersion + prev.dispersion).max(f64::EPSILON);
    let rise = last.mean_recall - prev.mean_recall;

    if rise > noise {
        return Trend::StillClimbing;
    }
    if -rise > noise {
        return Trend::Plateaued;
    }

    if n >= 3 {
        let earlier = &points[n - 3];
        let earlier_noise = (prev.dispersion + earlier.dispersion).max(f64::EPSILON);
        if prev.mean_recall - earlier.mean_recall > earlier_noise {
            return Trend::Plateaued;
        }
    }

    Trend::Inconclusive
}

/// The smallest measured example count at which the bar was met, if any.
pub fn smallest_sufficient_count(curve: &LearningCurve, bar: &ReadinessBar) -> Option<usize> {
    curve
        .points
        .iter()
        .filter(|p| p.n >= bar.min_examples)
        .find(|p| {
            p.mean_recall - curve.prevalence_baseline >= bar.accuracy_margin
                && p.mean_precision >= bar.min_precision
        })
        .map(|p| p.n)
}

/// F1 score of a label at a given decision threshold, over held-out predictions.
fn f1_at(probs: &[Vec<f32>], test: &[&EvalSample], label: usize, threshold: f64) -> f64 {
    let mut tp = 0usize;
    let mut fp = 0usize;
    let mut fn_count = 0usize;

    for (row, sample) in probs
        .iter()
        .zip(test)
        .filter(|(_, sample)| sample.is_clear(label))
    {
        let true_pos = sample.is_positive(label);
        let pred_pos = row.get(label).copied().unwrap_or(0.0) as f64 >= threshold;
        match (true_pos, pred_pos) {
            (true, true) => tp += 1,
            (false, true) => fp += 1,
            (true, false) => fn_count += 1,
            (false, false) => {}
        }
    }

    let denom = 2 * tp + fp + fn_count;
    if denom == 0 {
        0.0
    } else {
        (2 * tp) as f64 / denom as f64
    }
}

/// Calibrate a decision threshold per label on held-out predictions.
///
/// Each label gets the threshold that maximizes F1 on the held-out set, ties
/// broken toward the higher (more conservative) threshold. A label with no
/// held-out positives keeps the 0.5 default.
pub fn calibrate_thresholds(
    probs: &[Vec<f32>],
    test: &[&EvalSample],
    num_labels: usize,
) -> Vec<f64> {
    let mut thresholds = vec![0.5f64; num_labels];

    for (label, threshold) in thresholds.iter_mut().enumerate() {
        let has_positive = test.iter().any(|s| s.is_positive(label));
        if !has_positive {
            continue;
        }

        let mut best_t = 0.5f64;
        let mut best_f1 = f64::NEG_INFINITY;
        // Sweep 0.05..0.95 in 0.05 steps (1..=19 over 20).
        for step in 1..=19 {
            let candidate = step as f64 / 20.0;
            let f1 = f1_at(probs, test, label, candidate);
            if f1 >= best_f1 {
                best_f1 = f1;
                best_t = candidate;
            }
        }
        *threshold = best_t;
    }

    thresholds
}

/// The readiness criteria a label fails, or an empty list when it passes.
///
/// Split out of [`evaluate_readiness`] so the bar's behaviour — in particular
/// its rejection of LYRICAL's 17.8% recall over an 8.8% baseline — is testable
/// without training a model.
pub fn failed_criteria(
    recall: f64,
    prevalence_baseline: f64,
    precision: f64,
    n_examples: usize,
    separability_score: f64,
    bar: &ReadinessBar,
) -> Vec<String> {
    let mut failed = Vec::new();
    if n_examples < bar.min_examples {
        failed.push(format!("examples ({} < {})", n_examples, bar.min_examples));
    }
    if recall - prevalence_baseline < bar.accuracy_margin {
        failed.push(format!(
            "recall margin ({:.1}pp < {:.1}pp)",
            (recall - prevalence_baseline) * 100.0,
            bar.accuracy_margin * 100.0
        ));
    }
    if precision < bar.min_precision {
        failed.push(format!(
            "precision ({:.1}% < {:.1}%)",
            precision * 100.0,
            bar.min_precision * 100.0
        ));
    }
    if separability_score < bar.separability_floor {
        failed.push(format!(
            "separability ({:.2} < {:.2})",
            separability_score, bar.separability_floor
        ));
    }
    failed
}

/// Measure per-label readiness: held-out evaluation, calibrated thresholds,
/// separability, verdicts and, given a `curve_plan`, learning curves. Without
/// one, the verdicts carry no trend or sufficient count.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_readiness(
    samples: &[EvalSample],
    num_labels: usize,
    label_names: &[String],
    groups: &[FeatureGroup],
    epochs: usize,
    learning_rate: f64,
    weight_decay: f64,
    device: &Device,
    split_seed: u64,
    bar: &ReadinessBar,
    curve_plan: Option<CurvePlan>,
    progress: &dyn Progress,
) -> Result<ReadinessReport> {
    let (train, test) = deterministic_split(samples, HOLDOUT_FRACTION, split_seed);
    let settings = TrainingSettings {
        epochs,
        learning_rate,
        weight_decay,
    };
    let Evaluation {
        report,
        predictions: probs,
        ..
    } = train_and_evaluate_split(
        &train,
        &test,
        label_names,
        groups,
        settings,
        device,
        progress,
    )?;

    let thresholds = calibrate_thresholds(&probs, &test, num_labels);

    let separabilities = separability(samples);

    let n_labeled = samples.len();

    let mut verdicts = Vec::with_capacity(num_labels);
    let mut curves = Vec::new();

    for i in 0..num_labels {
        let curve = match curve_plan {
            Some(plan) => {
                let n_train_positive = train.iter().filter(|s| s.is_positive(i)).count();
                Some(learning_curve(
                    samples,
                    i,
                    label_names,
                    groups,
                    epochs,
                    learning_rate,
                    weight_decay,
                    device,
                    split_seed,
                    &absolute_schedule(n_train_positive, plan.fractions),
                    plan.draws,
                    progress,
                )?)
            }
            None => None,
        };
        let trend = curve.as_ref().map(|curve| detect_trend(&curve.points));
        let sufficient_count = curve
            .as_ref()
            .and_then(|curve| smallest_sufficient_count(curve, bar));

        let (recall, precision, n_examples, prevalence_baseline) = match report.per_label.get(i) {
            Some(m) => (
                m.recall,
                m.precision,
                m.n_train_positive + m.n_test_positive,
                m.prevalence_baseline,
            ),
            None => (0.0, 0.0, 0usize, 0.0),
        };

        let failed_criteria = failed_criteria(
            recall,
            prevalence_baseline,
            precision,
            n_examples,
            separabilities[i].score(),
            bar,
        );

        verdicts.push(ReadinessVerdict {
            label: label_names[i].clone(),
            ready: failed_criteria.is_empty(),
            failed_criteria,
            n_examples,
            n_labeled,
            prevalence_baseline,
            recall,
            precision,
            separability: separabilities[i],
            threshold: thresholds[i],
            trend,
            sufficient_count,
        });
        curves.extend(curve);
    }

    Ok(ReadinessReport {
        report,
        verdicts,
        thresholds,
        curves,
    })
}

/// Rank unlabeled candidate tracks by embedding similarity to a label's
/// existing labeled examples (design D5/D6).
///
/// Returns `(track_id, similarity)` sorted by descending similarity, at most
/// `limit` entries. This path needs no trained model and does not require the
/// label to be ready — it is the escape route the gate must never block.
pub fn suggest_candidates(
    labeled_embeddings: &[Vec<f32>],
    candidates: &[(TrackId, Vec<f32>)],
    limit: usize,
) -> Vec<(TrackId, f32)> {
    if labeled_embeddings.is_empty() || candidates.is_empty() {
        return Vec::new();
    }
    let label_centroid = centroid(labeled_embeddings);
    let mut scored: Vec<(TrackId, f32)> = candidates
        .iter()
        .map(|(id, e)| (*id, cosine_similarity(&label_centroid, e)))
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scored.truncate(limit.min(scored.len()));
    scored
}

#[cfg(any(test, feature = "lab"))]
/// Draw the reserved audit subset: a deterministic, uniformly random slice of
/// the labeled tracks that guided selection must never offer.
///
/// Guided selection points at unlabeled candidates; the audit subset is drawn
/// from the already-labeled pool so a validation pass can report how the model
/// does on tracks it was never steered toward, separately from overall held-out
/// accuracy (design D7). `fraction` is clamped to `[0, 1]`.
pub fn audit_subset_indices(total: usize, fraction: f64, seed: u64) -> Vec<usize> {
    let fraction = fraction.clamp(0.0, 1.0);
    let k = (total as f64 * fraction).round() as usize;
    sample_without_replacement(seed, total, k)
}

#[cfg(any(test, feature = "lab"))]
/// Accuracy measured on the reserved audit subset, reported separately from the
/// overall held-out figure (task 9.4).
///
/// Guided selection proposes tracks that resemble what is already labeled, so a
/// model can look good on the tracks it was steered toward while staying wrong
/// everywhere else. Reporting the audit subset — tracks the selection never saw
/// — alongside the overall figure is what makes that narrowing visible.
#[derive(Debug, Clone)]
pub struct AuditAccuracy {
    /// Number of labeled tracks in the reserved subset.
    pub n: usize,
    /// Top-1 accuracy over the subset.
    pub overall: f64,
    /// Per-label precision / recall over the subset, in label order. The
    /// prevalence baseline is copied in from the whole-library verdicts, so the
    /// audit figures are judged against the same yardstick as the overall ones
    /// rather than the subset's own (noisier) composition.
    pub per_label: Vec<crate::modeling::evaluation::LabelMetrics>,
}

#[cfg(any(test, feature = "lab"))]
/// Compute accuracy over a reserved subset of labeled tracks.
///
/// `subset_indices` name positions within `probs` / `samples`; `prevalence`
/// supplies the whole-library baseline per label so the audit report stays
/// comparable to the overall report (task 9.4).
pub fn audit_accuracy(
    probs: &[Vec<f32>],
    samples: &[&EvalSample],
    subset_indices: &[usize],
    label_names: &[String],
    prevalence: &[f64],
) -> AuditAccuracy {
    let num_labels = label_names.len();
    let mut n = 0usize;
    let mut correct = 0usize;
    let mut tp = vec![0usize; num_labels];
    let mut fp = vec![0usize; num_labels];
    let mut fn_count = vec![0usize; num_labels];
    let mut tn = vec![0usize; num_labels];

    for &i in subset_indices {
        let (Some(row), Some(sample)) = (probs.get(i), samples.get(i)) else {
            continue;
        };
        n += 1;

        let best = row
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(i, _)| i)
            .unwrap_or(0);
        if sample.is_positive(best) {
            correct += 1;
        }

        for l in (0..num_labels).filter(|&l| sample.is_clear(l)) {
            let true_pos = sample.is_positive(l);
            let pred_pos = row.get(l).copied().unwrap_or(0.0) >= 0.5;
            match (true_pos, pred_pos) {
                (true, true) => tp[l] += 1,
                (false, true) => fp[l] += 1,
                (true, false) => fn_count[l] += 1,
                (false, false) => tn[l] += 1,
            }
        }
    }

    let per_label = (0..num_labels)
        .map(|l| crate::modeling::evaluation::LabelMetrics {
            name: label_names[l].clone(),
            n_train_positive: 0,
            n_test_positive: tp[l] + fn_count[l],
            accuracy: if n > 0 {
                (tp[l] + tn[l]) as f64 / n as f64
            } else {
                0.0
            },
            precision: if tp[l] + fp[l] > 0 {
                tp[l] as f64 / (tp[l] + fp[l]) as f64
            } else {
                0.0
            },
            recall: if tp[l] + fn_count[l] > 0 {
                tp[l] as f64 / (tp[l] + fn_count[l]) as f64
            } else {
                0.0
            },
            prevalence_baseline: prevalence.get(l).copied().unwrap_or(0.0),
        })
        .collect();

    AuditAccuracy {
        n,
        overall: if n > 0 {
            correct as f64 / n as f64
        } else {
            0.0
        },
        per_label,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Example;
    use crate::catalog::dedup::SongKey;

    #[test]
    fn empty_config_uses_the_default_bar() {
        let bar = ReadinessBar::from(&ReadinessConfig::default());
        let d = ReadinessBar::default();
        assert_eq!(bar.accuracy_margin, d.accuracy_margin);
        assert_eq!(bar.min_precision, d.min_precision);
        assert_eq!(bar.min_examples, d.min_examples);
        assert_eq!(bar.separability_floor, d.separability_floor);
    }

    #[test]
    fn configured_percentages_are_scaled_to_fractions() {
        let config = ReadinessConfig {
            accuracy_margin_pp: Some(10.0),
            min_precision: Some(75.0),
            min_examples: Some(3),
            separability_floor: Some(0.4),
        };
        let bar = ReadinessBar::from(&config);
        assert!((bar.accuracy_margin - 0.10).abs() < 1e-9);
        assert!((bar.min_precision - 0.75).abs() < 1e-9);
        assert_eq!(bar.min_examples, 3);
        assert_eq!(bar.separability_floor, 0.4);
    }

    fn point(n: usize, mean_recall: f64, dispersion: f64) -> CurvePoint {
        CurvePoint {
            n,
            mean_recall,
            mean_precision: 0.6,
            dispersion,
        }
    }

    const YES: Option<Example> = Some(Example::Positive);
    const PARTLY: Option<Example> = Some(Example::Partly);
    const NO: Option<Example> = Some(Example::Negative);

    /// A sample of a song of its own, hearing `clap` and playing `roles`.
    fn sample(clap: Vec<f32>, roles: &[Option<Example>]) -> EvalSample {
        EvalSample {
            song: SongKey::from(format!("{clap:?}")),
            clap,
            muq: Vec::new(),
            computed: None,
            roles: roles.to_vec(),
            format: "mp3".into(),
            duration_secs: None,
        }
    }

    /// Forty songs of two labels that CLAP tells apart.
    fn separable_samples() -> Vec<EvalSample> {
        (0..40)
            .map(|i| {
                let jitter = i as f32 * 1e-3;
                if i % 2 == 0 {
                    sample(vec![0.9 - jitter, 0.1 + jitter], &[YES, NO])
                } else {
                    sample(vec![0.1 + jitter, 0.9 - jitter], &[NO, YES])
                }
            })
            .collect()
    }

    fn measure(samples: &[EvalSample], curve_plan: Option<CurvePlan>) -> ReadinessReport {
        evaluate_readiness(
            samples,
            2,
            &["A".to_string(), "B".to_string()],
            &[],
            5,
            0.05,
            0.0,
            &Device::Cpu,
            1,
            &ReadinessBar::default(),
            curve_plan,
            &crate::infra::progress::NoProgress,
        )
        .unwrap()
    }

    #[test]
    fn separability_ignores_partly_and_unrated_samples() {
        let clear = separable_samples();
        let expected = separability(&clear)[0].loo_agreement;

        for role in [PARTLY, None] {
            let mut samples = clear.clone();
            samples
                .extend((0..20).map(|i| sample(vec![0.9 - i as f32 * 1e-3, 0.1005], &[role, NO])));
            assert_eq!(
                separability(&samples)[0].loo_agreement,
                expected,
                "{role:?}"
            );
        }
    }

    #[test]
    fn thresholds_ignore_partly_and_unrated_samples() {
        let clear = [sample(vec![1.0], &[YES]), sample(vec![2.0], &[NO])];
        let clear_scores = [vec![0.6f32], vec![0.3]];
        let expected = calibrate_thresholds(&clear_scores, &clear.iter().collect::<Vec<_>>(), 1);

        for role in [PARTLY, None] {
            let left_out = sample(vec![3.0], &[role]);
            let test: Vec<&EvalSample> = clear.iter().chain([&left_out]).collect();
            for score in [0.1f32, 0.95] {
                let scores = [&clear_scores[..], &[vec![score]]].concat();
                assert_eq!(
                    calibrate_thresholds(&scores, &test, 1),
                    expected,
                    "{role:?} scored {score}"
                );
            }
        }
    }

    #[test]
    fn example_counts_ignore_partly_and_unrated_samples() {
        let mut samples = separable_samples();
        samples.extend((0..10).map(|i| sample(vec![0.8, i as f32 * 0.01], &[PARTLY, NO])));
        samples.extend((0..10).map(|i| sample(vec![0.7, i as f32 * 0.01], &[None, NO])));

        assert_eq!(measure(&samples, None).verdicts[0].n_examples, 20);
    }

    #[test]
    fn separated_labels_score_high_separability() {
        // Label 0 lives near +x, label 1 near +y: each example's nearest
        // neighbour is its own kind, so LOO agreement is 1.0.
        let mut samples = Vec::new();
        for i in 0..20 {
            let jitter = i as f32 * 1e-3;
            samples.push(sample(vec![0.99 - jitter, 0.01 + jitter], &[YES, NO]));
            samples.push(sample(vec![0.01 + jitter, 0.99 - jitter], &[NO, YES]));
        }

        let seps = separability(&samples);
        assert_eq!(seps.len(), 2);
        for s in &seps {
            assert!(
                (s.loo_agreement - 1.0).abs() < 1e-9,
                "cleanly separated clusters must agree with themselves, got {}",
                s.loo_agreement
            );
            assert!(s.score() > 0.9);
        }
    }

    #[test]
    fn overlapping_labels_score_low_separability() {
        // Positives and negatives are drawn from the same small region, so a
        // nearest neighbour is only right about half the time.
        let mut samples = Vec::new();
        for i in 0..40 {
            let jitter = (i as f32 % 7.0) * 1e-3;
            samples.push(sample(
                vec![0.5 + jitter, 0.5 - jitter],
                &[if i % 2 == 0 { YES } else { NO }],
            ));
        }

        let seps = separability(&samples);
        assert!(
            seps[0].loo_agreement < 0.8,
            "overlapping examples must not look separable, got {}",
            seps[0].loo_agreement
        );
    }

    #[test]
    fn trend_distinguishes_climbing_plateau_and_noise() {
        // Clearly rising beyond noise.
        let climbing = vec![
            point(10, 0.10, 0.01),
            point(20, 0.20, 0.01),
            point(40, 0.35, 0.01),
        ];
        assert_eq!(detect_trend(&climbing), Trend::StillClimbing);

        // Rose then flattened: the classic plateau signature.
        let plateau = vec![
            point(10, 0.10, 0.01),
            point(20, 0.30, 0.01),
            point(40, 0.31, 0.01),
        ];
        assert_eq!(detect_trend(&plateau), Trend::Plateaued);

        // Dispersion exceeds the difference between points: cannot tell.
        let inconclusive = vec![
            point(10, 0.10, 0.15),
            point(20, 0.20, 0.15),
            point(40, 0.22, 0.15),
        ];
        assert_eq!(detect_trend(&inconclusive), Trend::Inconclusive);

        // A single point says nothing.
        assert_eq!(detect_trend(&[point(10, 0.5, 0.0)]), Trend::Inconclusive);
    }

    #[test]
    fn sufficient_count_reports_when_the_bar_is_met() {
        let bar = ReadinessBar::default();
        let curve = LearningCurve {
            label_index: 0,
            label: "X".to_string(),
            prevalence_baseline: 0.10,
            test_n_positive: 20,
            points: vec![
                point(20, 0.20, 0.01),
                point(40, 0.30, 0.01),
                point(60, 0.45, 0.01), // recall margin 0.35 >= 0.25, precision 0.6
            ],
        };
        assert_eq!(smallest_sufficient_count(&curve, &bar), Some(60));

        // Below the bar everywhere: no sufficient count.
        let weak = LearningCurve {
            label_index: 0,
            label: "X".to_string(),
            prevalence_baseline: 0.10,
            test_n_positive: 20,
            points: vec![point(20, 0.15, 0.01), point(60, 0.20, 0.01)],
        };
        assert_eq!(smallest_sufficient_count(&weak, &bar), None);
    }

    #[test]
    fn calibrated_threshold_separates_positives_from_negatives() {
        // Positives score ~0.95, negatives ~0.05 for label 0.
        let probs = vec![vec![0.95f32], vec![0.95], vec![0.05], vec![0.05]];
        let samples: Vec<EvalSample> = vec![
            sample(vec![0.0; 2], &[YES]),
            sample(vec![0.0; 2], &[YES]),
            sample(vec![0.0; 2], &[NO]),
            sample(vec![0.0; 2], &[NO]),
        ];
        let test: Vec<&EvalSample> = samples.iter().collect();

        let thresholds = calibrate_thresholds(&probs, &test, 1);
        assert!(
            thresholds[0] > 0.1 && thresholds[0] < 0.95,
            "threshold should land between the two modes, got {}",
            thresholds[0]
        );
        assert!(
            (f1_at(&probs, &test, 0, thresholds[0]) - 1.0).abs() < 1e-9,
            "a separating threshold must achieve perfect F1"
        );
    }

    #[test]
    fn sampling_is_distinct_and_deterministic() {
        let a = sample_without_replacement(42, 10, 4);
        let b = sample_without_replacement(42, 10, 4);
        assert_eq!(a, b, "same seed must reproduce the same draw");
        assert_eq!(a.len(), 4);
        let mut sorted = a.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 4, "draw must not repeat an index");

        let other = sample_without_replacement(43, 10, 4);
        assert_ne!(a, other, "different seeds should usually differ");
    }

    #[test]
    fn absolute_schedule_spans_fractions_and_deduplicates() {
        assert_eq!(
            absolute_schedule(80, &[0.125, 0.25, 0.5, 0.75, 1.0]),
            vec![10, 20, 40, 60, 80]
        );
        // Small counts still produce at least the fractional floor.
        assert_eq!(
            absolute_schedule(3, &[0.125, 0.25, 0.5, 1.0]),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn the_default_bar_rejects_lyrical_at_seventeen_percent() {
        // LYRICAL: 81 of 917 (8.8% prevalence), ~17.8% held-out recall. Its
        // recall clears chance by only ~9 pp, far below the 25 pp bar.
        let bar = ReadinessBar::default();
        let prevalence = 81.0 / 917.0;
        let failed = failed_criteria(0.178, prevalence, 0.0, 81, 0.2, &bar);
        assert!(!failed.is_empty(), "LYRICAL must fail the bar");
        assert!(
            failed.iter().any(|f| f.starts_with("recall margin")),
            "LYRICAL's 9 pp margin must trigger the recall-margin criterion, got {:?}",
            failed
        );
    }

    #[test]
    fn the_default_bar_passes_a_strong_label() {
        // A high-prevalence, well-separated label clears every criterion.
        let bar = ReadinessBar::default();
        let failed = failed_criteria(0.92, 0.60, 0.83, 553, 0.95, &bar);
        assert!(
            failed.is_empty(),
            "strong label should pass, got {:?}",
            failed
        );
    }

    #[test]
    fn candidates_are_ranked_by_similarity_to_labeled_examples() {
        // Labeled examples near +x. Candidates near +x (close), near +y
        // (mid), and near -x (far) must come back in that order, purely from
        // embedding similarity — no classifier is involved (task 9.2).
        let labeled = vec![vec![0.99f32, 0.01]];
        let candidates = vec![
            (TrackId(2), vec![-0.99f32, 0.01]),
            (TrackId(1), vec![0.01f32, 0.99]),
            (TrackId(3), vec![0.98f32, 0.02]),
        ];

        let ranked = suggest_candidates(&labeled, &candidates, 10);
        assert_eq!(ranked.len(), 3);
        assert_eq!(ranked[0].0, TrackId(3), "nearest candidate first");
        assert_eq!(ranked[1].0, TrackId(1));
        assert_eq!(ranked[2].0, TrackId(2));
        assert!(
            ranked[0].1 > ranked[2].1,
            "similarity must fall with distance"
        );

        // An empty side degrades to nothing rather than panicking.
        assert!(suggest_candidates(&[], &candidates, 10).is_empty());
        assert!(suggest_candidates(&labeled, &[], 10).is_empty());
    }

    #[test]
    fn audit_subset_is_a_fraction_of_the_labeled_pool() {
        let idx = audit_subset_indices(100, 0.2, 7);
        assert_eq!(idx.len(), 20);
        let mut sorted = idx.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), 20, "audit subset must be distinct");

        // Deterministic: same seed, same subset.
        assert_eq!(idx, audit_subset_indices(100, 0.2, 7));
        // Full fraction draws the whole pool.
        assert_eq!(audit_subset_indices(10, 1.0, 1).len(), 10);
        // Zero fraction draws nothing.
        assert!(audit_subset_indices(10, 0.0, 1).is_empty());
    }

    #[test]
    fn audit_accuracy_is_computed_separately_from_the_overall_figure() {
        // Two labels. True labels: A on samples 0/1, B on samples 2/3.
        let samples: Vec<EvalSample> = vec![
            sample(vec![0.0; 2], &[YES, NO]),
            sample(vec![0.0; 2], &[YES, NO]),
            sample(vec![0.0; 2], &[NO, YES]),
            sample(vec![0.0; 2], &[NO, YES]),
        ];
        let refs: Vec<&EvalSample> = samples.iter().collect();
        // Predictions: for label A, samples 0 and 3 fire (one TP, one FP); for
        // label B, samples 1 and 2 fire (one TP, one FP).
        let probs = vec![
            vec![0.9f32, 0.1],
            vec![0.1, 0.9],
            vec![0.1, 0.9],
            vec![0.9, 0.1],
        ];
        let names = vec!["A".to_string(), "B".to_string()];
        // The subset covers samples 0..3 (all four). Prevalence baselines are
        // copied from the whole library, which here says 50% for each label.
        let acc = audit_accuracy(&probs, &refs, &[0, 1, 2, 3], &names, &[0.5, 0.5]);

        assert_eq!(acc.n, 4);
        // Top-1 is correct only where the argmax matches a true label:
        // sample 0 (A) correct, sample 1 (A but B predicted) wrong,
        // sample 2 (B) correct, sample 3 (B but A predicted) wrong => 2/4.
        assert!((acc.overall - 0.5).abs() < 1e-9);
        // Label A: TP=1, FP=1, FN=1, TN=1.
        assert!((acc.per_label[0].recall - 0.5).abs() < 1e-9);
        assert!((acc.per_label[0].precision - 0.5).abs() < 1e-9);
        // Baseline is the library value, not the subset's own composition.
        assert!((acc.per_label[0].prevalence_baseline - 0.5).abs() < 1e-9);
    }

    #[test]
    fn audit_accuracy_ignores_indices_outside_the_samples() {
        let samples: Vec<EvalSample> = vec![sample(vec![0.0; 2], &[YES])];
        let refs: Vec<&EvalSample> = samples.iter().collect();
        let probs = vec![vec![0.9f32]];
        let acc = audit_accuracy(&probs, &refs, &[0, 5, 99], &["A".to_string()], &[0.5]);
        assert_eq!(
            acc.n, 1,
            "out-of-range indices must be skipped, not counted"
        );
    }

    #[test]
    fn separability_is_measured_on_clap_alone() {
        // CLAP cannot tell the labels apart; MuQ separates them perfectly.
        let with_muq: Vec<EvalSample> = (0..40)
            .map(|i| {
                let label = if i % 2 == 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                let roles = if i % 2 == 0 { &[YES, NO] } else { &[NO, YES] };
                EvalSample {
                    muq: label,
                    ..sample(vec![1.0, i as f32 / 40.0], roles)
                }
            })
            .collect();
        let without_muq: Vec<EvalSample> = with_muq
            .iter()
            .map(|s| EvalSample {
                muq: Vec::new(),
                ..s.clone()
            })
            .collect();

        let scores = |samples: &[EvalSample]| -> Vec<f64> {
            let report = measure(
                samples,
                Some(CurvePlan {
                    fractions: &[1.0],
                    draws: 1,
                }),
            );
            report
                .verdicts
                .iter()
                .map(|v| v.separability.score())
                .collect()
        };

        assert_eq!(scores(&with_muq), scores(&without_muq));
    }

    #[test]
    fn a_learning_curve_holds_the_heldout_set_constant() {
        let samples = separable_samples();

        let device = Device::Cpu;
        let names = vec!["A".to_string(), "B".to_string()];
        let curve = learning_curve(
            &samples,
            0,
            &names,
            &[],
            60,
            0.05,
            0.0,
            &device,
            1,
            &[4, 8, 16],
            2,
            &crate::infra::progress::NoProgress,
        )
        .unwrap();

        // Every point shares the same held-out set.
        assert!(curve.test_n_positive > 0);
        assert_eq!(curve.points.len(), 3);
        assert!(curve.points.iter().all(|p| p.n <= 16));
        // Separable data: recall at the top of the curve should be high.
        let top = &curve.points[curve.points.len() - 1];
        assert!(
            top.mean_recall > 0.7,
            "separable label should recall well at the top of its curve, got {}",
            top.mean_recall
        );
    }
}

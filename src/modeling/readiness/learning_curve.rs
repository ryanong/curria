//! How held-out performance changes with a label's example count.

use anyhow::Result;
use candle_core::Device;
use serde::{Deserialize, Serialize};

use crate::infra::progress::Progress;
use crate::modeling::evaluation::{
    EvalSample, HOLDOUT_FRACTION, TrainingSettings, deterministic_split, train_and_evaluate_split,
};
use crate::modeling::featurization::FeatureGroup;
use crate::modeling::readiness::bar::ReadinessBar;
use crate::modeling::readiness::sampling::sample_without_replacement;

/// Default learning-curve schedule, as fractions of the label's example count.
///
/// Five points from an eighth of the examples up to all of them. More points
/// would resolve the knee better; these keep a full readiness pass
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modeling::readiness::test_samples::separable_samples;

    fn point(n: usize, mean_recall: f64, dispersion: f64) -> CurvePoint {
        CurvePoint {
            n,
            mean_recall,
            mean_precision: 0.6,
            dispersion,
        }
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

//! The whole measurement: one verdict per label, with the evidence behind it.

use anyhow::Result;
use candle_core::Device;
use serde::{Deserialize, Serialize};

use crate::infra::progress::Progress;
use crate::modeling::evaluation::{
    EvalReport, EvalSample, Evaluation, HOLDOUT_FRACTION, TrainingSettings, deterministic_split,
    train_and_evaluate_split,
};
use crate::modeling::featurization::FeatureGroup;
use crate::modeling::readiness::bar::{ReadinessBar, failed_criteria};
use crate::modeling::readiness::learning_curve::{
    CurvePlan, LearningCurve, Trend, absolute_schedule, detect_trend, learning_curve,
    smallest_sufficient_count,
};
use crate::modeling::readiness::separability::{Separability, separability};
use crate::modeling::readiness::thresholds::calibrate_thresholds;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modeling::readiness::test_samples::{NO, PARTLY, YES, sample, separable_samples};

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
    fn example_counts_ignore_partly_and_unrated_samples() {
        let mut samples = separable_samples();
        samples.extend((0..10).map(|i| sample(vec![0.8, i as f32 * 0.01], &[PARTLY, NO])));
        samples.extend((0..10).map(|i| sample(vec![0.7, i as f32 * 0.01], &[None, NO])));

        assert_eq!(measure(&samples, None).verdicts[0].n_examples, 20);
    }

    #[test]
    fn separability_is_measured_on_the_matching_embedding_alone() {
        // Only the tagging embedding tells the labels apart, and perfectly.
        let with_tagging: Vec<EvalSample> = (0..40)
            .map(|i| {
                let label = if i % 2 == 0 {
                    vec![1.0, 0.0]
                } else {
                    vec![0.0, 1.0]
                };
                let roles = if i % 2 == 0 { &[YES, NO] } else { &[NO, YES] };
                EvalSample {
                    tagging: label,
                    ..sample(vec![1.0, i as f32 / 40.0], roles)
                }
            })
            .collect();
        let without_tagging: Vec<EvalSample> = with_tagging
            .iter()
            .map(|s| EvalSample {
                tagging: Vec::new(),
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

        assert_eq!(scores(&with_tagging), scores(&without_tagging));
    }
}

//! Accuracy on labeled tracks that guided selection never offered.

use crate::modeling::evaluation::{EvalSample, LabelMetrics};
use crate::modeling::readiness::sampling::sample_without_replacement;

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
    pub per_label: Vec<LabelMetrics>,
}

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
        .map(|l| LabelMetrics {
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
    use crate::modeling::readiness::test_samples::{NO, YES, sample};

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
}

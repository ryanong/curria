//! Choosing the score at which each label counts as predicted.

use crate::modeling::evaluation::EvalSample;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modeling::readiness::test_samples::{NO, PARTLY, YES, sample};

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
}

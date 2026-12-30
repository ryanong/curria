//! Whether a label can be told apart in the embedding space at all, without
//! training anything.

use serde::{Deserialize, Serialize};

use crate::embedding::vectors::{centroid, cosine_similarity};
use crate::modeling::evaluation::EvalSample;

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

/// Per-label separability over the stored embeddings.
///
/// Measured on the matching embedding alone: it answers "which tracks are
/// similar?" better than the tagging one does. Returns one [`Separability`] per label, each over the samples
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
                .map(|other| (cosine_similarity(&sample.matching, &other.matching), other))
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
        .map(|s| s.matching.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modeling::readiness::test_samples::{NO, PARTLY, YES, sample, separable_samples};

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
}

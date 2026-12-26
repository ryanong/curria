//! The bar a label is measured against, and which parts of it a label fails.

use serde::{Deserialize, Serialize};

use crate::infra::config::ReadinessConfig;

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
    /// Minimum separability score in `[0, 1]` (see [`super::Separability::score`]).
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

/// The readiness criteria a label fails, or an empty list when it passes.
///
/// Split out of [`super::evaluate_readiness`] so the bar's behaviour — in particular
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

#[cfg(test)]
mod tests {
    use super::*;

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
}

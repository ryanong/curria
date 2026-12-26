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
//! * [`thresholds`] — the score at which each label counts as predicted.
//! * [`ReadinessBar`] — the usefulness bar a verdict is measured against:
//!   accuracy margin above the label's own prevalence, precision, a minimum
//!   example count, and a separability floor.
//! * [`evaluate_readiness`] — the whole measurement, producing per-label
//!   verdicts, calibrated thresholds and learning-curve evidence in one pass.
//!
//! The measurement functions are pure over their inputs: the only randomness
//! is in [`sampling`], seeded from the split seed, so two runs over the same
//! library reproduce the same verdicts.

#[cfg(any(test, feature = "lab"))]
pub mod audit;
mod bar;
pub mod learning_curve;
mod sampling;
pub mod separability;
#[cfg(test)]
mod test_samples;
pub mod thresholds;
mod verdict;

pub use bar::{ReadinessBar, failed_criteria};
pub use learning_curve::{CurveFindings, CurvePlan, CurvePoint, LearningCurve, Trend};
pub use separability::Separability;
pub use thresholds::calibrate_thresholds;
pub use verdict::{ReadinessReport, ReadinessVerdict, evaluate_readiness};

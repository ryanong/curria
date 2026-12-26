//! Train the multi-label classifier on the tracks' label fits, measure
//! each label's readiness on held-out data, and save the model with its
//! verdicts.

use anyhow::Result;
use candle_core::Tensor;
use rusqlite::Connection;
use std::collections::BTreeSet;

use crate::catalog::{CatalogRepository, Example, LabelRepository};
use crate::embedding::encoder::{ClapTextEncoder, describe_device, detect_device};
use crate::embedding::vectors::cosine_similarity;
use crate::features::AudioFeatures;
use crate::infra::db::Db;
use crate::infra::progress::Progress;
use crate::modeling::classifier::{DEFAULT_WEIGHT_DECAY, MultiLabelClassifier, TrainingTargets};
use crate::modeling::errors::TrainingError;
use crate::modeling::evaluation::{self, EvalSample};
use crate::modeling::featurization::{FeatureStandardizer, RETAINED_GROUPS, build_feature_vector};
use crate::modeling::readiness::{self, CurvePlan, ReadinessBar, ReadinessReport};
use crate::modeling::repository::ModelRepository;
use crate::modeling::track_inputs::{MissingInput, TrackInputReader};
use crate::modeling::trained_model::{ModelId, TrainedModel};

/// Training epochs chosen by `examples/sweep_training.rs`; re-run it before
/// changing this or [`DEFAULT_LEARNING_RATE`].
pub const DEFAULT_EPOCHS: usize = 500;
pub const DEFAULT_LEARNING_RATE: f64 = 0.01;

/// How much a training run measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Check {
    /// Held-out evaluation, thresholds and verdicts: seconds, for an update
    /// that follows the user's ratings.
    Quick,
    /// As quick, plus the learning curves that say whether more examples
    /// would help.
    #[default]
    Full,
}

impl Check {
    fn curve_plan(self) -> Option<CurvePlan<'static>> {
        match self {
            Self::Quick => None,
            Self::Full => Some(CurvePlan::default()),
        }
    }
}

/// How to train.
#[derive(Debug, Clone)]
pub struct TrainOptions {
    pub epochs: usize,
    pub learning_rate: f64,
    /// Also measure how well CLAP's text encoder alone matches each label.
    pub zero_shot_baseline: bool,
    /// Train on the fits as they stood at this time rather than now.
    pub as_of: Option<String>,
    pub check: Check,
}

impl Default for TrainOptions {
    fn default() -> Self {
        Self {
            epochs: DEFAULT_EPOCHS,
            learning_rate: DEFAULT_LEARNING_RATE,
            zero_shot_baseline: false,
            as_of: None,
            check: Check::Full,
        }
    }
}

/// What a training run did and measured.
pub struct TrainOutcome {
    pub label_names: Vec<String>,
    /// Assigned examples per label, in `label_names` order.
    pub label_counts: Vec<usize>,
    /// Labeled tracks the model was trained on.
    pub trained_on: usize,
    /// Zero-shot accuracy per label, when requested.
    pub zero_shot: Option<Vec<f64>>,
    /// The bar readiness was measured against.
    pub bar: ReadinessBar,
    /// Held-out evaluation, thresholds and verdicts. `None` when the
    /// measurement could not run; the model is then unverified, not unready.
    pub readiness: Option<ReadinessReport>,
    /// Per-label accuracy of the shipped model on its own training data.
    pub in_sample_accuracy: Vec<f64>,
    pub model_id: ModelId,
    /// Width of the computed-feature block.
    pub computed_dims: usize,
    /// Tracks the standardization statistics were fit on.
    pub standardizer_fit_n: usize,
}

pub struct TrainModel<'a> {
    db: &'a Db,
    bar: ReadinessBar,
}

impl<'a> TrainModel<'a> {
    pub fn new(db: &'a Db, bar: ReadinessBar) -> Self {
        Self { db, bar }
    }

    /// Train, measure and save. Progress advances once after the readiness
    /// measurement and once after the production fit; cancellation is checked
    /// before each.
    pub fn run(
        &self,
        options: &TrainOptions,
        progress: &dyn Progress,
    ) -> Result<TrainOutcome, TrainingError> {
        let (outcome, ()) = self.run_then(options, progress, |_| Ok(()))?;
        Ok(outcome)
    }

    /// As [`run`](Self::run), with `follow_up` in the transaction that saves
    /// the model: should it fail, or the run be cancelled before it ends, the
    /// model is not saved either.
    pub(crate) fn run_then<T>(
        &self,
        options: &TrainOptions,
        progress: &dyn Progress,
        follow_up: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<(TrainOutcome, T), TrainingError> {
        let labels = LabelRepository::new(self.db.conn());
        let assignments = positive_assignments(&labels)?;
        if assignments.is_empty() {
            return Err(TrainingError::NoLabeledTracks);
        }

        let label_names: Vec<String> = assignments
            .values()
            .flatten()
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        progress.note(&format!(
            "Discovered {} labels: {:?}",
            label_names.len(),
            label_names
        ));
        let label_counts: Vec<usize> = label_names
            .iter()
            .map(|name| {
                assignments
                    .values()
                    .flatten()
                    .filter(|l| *l == name)
                    .count()
            })
            .collect();

        let as_of = match &options.as_of {
            Some(at) => labels.normalize_time(at)?,
            None => labels.now()?,
        };
        let historical = options.as_of.as_ref().map(|_| as_of.as_str());
        let samples = self.training_samples(&label_names, historical)?;
        progress.note(&format!("Training on {} labeled tracks", samples.len()));

        let zero_shot = if options.zero_shot_baseline {
            Some(zero_shot_baseline(&samples, &label_names, progress)?)
        } else {
            None
        };

        progress.start(2);
        let device = detect_device()?;
        progress.note(describe_device(&device));
        let bar = &self.bar;
        progress.note(&format!(
            "Readiness bar: recall >= prevalence + {:.0}pp, precision >= {:.0}%, \
             >= {} examples, separability >= {:.2}",
            bar.accuracy_margin * 100.0,
            bar.min_precision * 100.0,
            bar.min_examples,
            bar.separability_floor,
        ));

        // Measured before the production model is fit on all data, because
        // the number that matters is the one measured on data the model never
        // saw.
        ensure_not_cancelled(progress)?;
        let readiness = match readiness::evaluate_readiness(
            &samples,
            label_names.len(),
            &label_names,
            RETAINED_GROUPS,
            options.epochs,
            options.learning_rate,
            DEFAULT_WEIGHT_DECAY,
            &device,
            evaluation::SPLIT_SEED,
            bar,
            options.check.curve_plan(),
            progress,
        ) {
            Ok(report) => Some(report),
            Err(e) => {
                ensure_not_cancelled(progress)?;
                progress.note(&format!("\nSkipping readiness measurement: {e}"));
                None
            }
        };
        progress.advance(1);

        // The shipped model is fit on every labeled track, so its
        // standardization statistics are fit on every labeled track too: the
        // two must describe the same data. The held-out numbers above come
        // from the split fit, which is where leakage would matter.
        ensure_not_cancelled(progress)?;
        let computed: Vec<AudioFeatures> =
            samples.iter().filter_map(|s| s.computed.clone()).collect();
        let standardizer = FeatureStandardizer::fit(RETAINED_GROUPS, &computed);
        let (head, in_sample_accuracy) = fit(
            &samples,
            label_names.len(),
            &standardizer,
            options,
            &device,
            progress,
        )?;
        progress.advance(1);

        let computed_dims = standardizer.dim();
        let standardizer_fit_n = standardizer.fit_n;
        let model = TrainedModel::new(
            label_names.clone(),
            head,
            standardizer,
            readiness.as_ref().map(|r| r.thresholds.clone()),
        );
        ensure_not_cancelled(progress)?;
        let tx = self.db.transaction()?;
        let model_id = save(&tx, &model, readiness.as_ref(), &as_of, options.check)?;
        let followed_up = follow_up(&tx)?;
        ensure_not_cancelled(progress)?;
        tx.commit()?;

        let outcome = TrainOutcome {
            label_names,
            label_counts,
            trained_on: samples.len(),
            zero_shot,
            bar: self.bar,
            readiness,
            in_sample_accuracy,
            model_id,
            computed_dims,
            standardizer_fit_n,
        };
        Ok((outcome, followed_up))
    }

    /// One example per track with a fit for any of `label_names` (as of
    /// `as_of`, when given), built from its audio source, embeddings and
    /// computed features — never its tags, which only identify copies of a
    /// song. Fails when any of those tracks is missing an input.
    ///
    /// Each sample carries the *ingredients* of a feature vector:
    /// standardization cannot be fit until after the held-out split, so no
    /// vector is built here.
    fn training_samples(
        &self,
        label_names: &[String],
        as_of: Option<&str>,
    ) -> Result<Vec<EvalSample>, TrainingError> {
        let catalog = CatalogRepository::new(self.db.conn());
        let labels = LabelRepository::new(self.db.conn());
        let inputs = TrackInputReader::new(self.db.conn())?;
        let mut songs = catalog.song_keys()?;
        let mut samples = Vec::new();
        let mut without_embedding = Vec::new();
        let mut without_features = Vec::new();

        for (source, examples) in labels.training_set(as_of)? {
            if !examples.teaches_any(label_names) {
                continue;
            }
            let inputs = match inputs.read(source.id)? {
                Ok(inputs) => inputs,
                Err(MissingInput::Embedding) => {
                    without_embedding.push(source.path);
                    continue;
                }
                Err(MissingInput::Features) => {
                    without_features.push(source.path);
                    continue;
                }
            };
            samples.push(EvalSample {
                song: songs
                    .remove(&source.id)
                    .expect("a training track is in the catalog"),
                clap: inputs.clap,
                muq: inputs.muq,
                computed: Some(inputs.computed),
                roles: label_names
                    .iter()
                    .map(|name| examples.role_for(name))
                    .collect(),
                format: evaluation::format_of_path(&source.path),
                duration_secs: source.duration_secs,
            });
        }

        if let Some(example) = without_embedding.first() {
            return Err(TrainingError::MissingEmbeddings {
                count: without_embedding.len(),
                example: example.clone(),
            });
        }
        if let Some(example) = without_features.first() {
            return Err(TrainingError::MissingFeatures {
                count: without_features.len(),
                example: example.clone(),
            });
        }
        Ok(samples)
    }
}

/// Save the model, its label snapshot time and its readiness verdicts. A quick
/// model takes the place of the previous quick one.
fn save(
    conn: &Connection,
    model: &TrainedModel,
    readiness: Option<&ReadinessReport>,
    as_of: &str,
    check: Check,
) -> Result<ModelId> {
    let models = ModelRepository::new(conn);
    let model_id = match check {
        Check::Quick => models.replace_quick(model)?,
        Check::Full => models.save(model)?,
    };
    models.record_trained_as_of(model_id, as_of)?;
    if let Some(report) = readiness {
        models.save_readiness(model_id, &report.verdicts, &report.curves)?;
    }
    Ok(model_id)
}

fn ensure_not_cancelled(progress: &dyn Progress) -> Result<(), TrainingError> {
    if progress.is_cancelled() {
        return Err(TrainingError::Cancelled);
    }
    Ok(())
}

/// Fit the production head on every sample.
fn fit(
    samples: &[EvalSample],
    num_labels: usize,
    standardizer: &FeatureStandardizer,
    options: &TrainOptions,
    device: &candle_core::Device,
    progress: &dyn Progress,
) -> Result<(MultiLabelClassifier, Vec<f64>)> {
    let features: Vec<f32> = samples
        .iter()
        .flat_map(|s| build_feature_vector(&s.clap, &s.muq, s.computed.as_ref(), standardizer))
        .collect();
    let roles: Vec<&[Option<Example>]> = samples.iter().map(|s| s.roles.as_slice()).collect();
    let feature_dim = features.len() / samples.len();

    let head = MultiLabelClassifier::new(feature_dim, num_labels, device)?;
    let features = Tensor::from_vec(features, &[samples.len(), feature_dim], device)?;
    let targets = TrainingTargets::new(&roles, num_labels, device)?;
    let accuracies = head.train(
        &features,
        &targets,
        options.epochs,
        options.learning_rate,
        DEFAULT_WEIGHT_DECAY,
        progress,
    )?;
    Ok((head, accuracies))
}

/// How often each label's own name, read by CLAP's text encoder, is the
/// closest label to a track that carries it.
fn zero_shot_baseline(
    samples: &[EvalSample],
    label_names: &[String],
    progress: &dyn Progress,
) -> Result<Vec<f64>> {
    progress.note("\nComputing zero-shot baseline...");
    let device = detect_device()?;
    progress.note(describe_device(&device));
    let text_encoder = ClapTextEncoder::new(&device)?;
    for note in text_encoder.notes() {
        progress.note(note);
    }

    let label_embeddings: Vec<Vec<f32>> = label_names
        .iter()
        .map(|name| text_encoder.encode_text(name))
        .collect::<Result<_>>()?;

    let mut correct = vec![0usize; label_names.len()];
    let mut total = vec![0usize; label_names.len()];
    for sample in samples {
        let best = label_embeddings
            .iter()
            .enumerate()
            .map(|(i, label)| (i, cosine_similarity(&sample.clap, label)))
            .fold((0, f32::NEG_INFINITY), |best, next| {
                if next.1 > best.1 { next } else { best }
            })
            .0;
        for i in (0..label_names.len()).filter(|&i| sample.is_positive(i)) {
            total[i] += 1;
            correct[i] += usize::from(i == best);
        }
    }

    Ok(correct
        .iter()
        .zip(&total)
        .map(|(&c, &t)| if t > 0 { c as f64 / t as f64 } else { 0.0 })
        .collect())
}

/// Track path → the labels it currently holds a positive fit for: which
/// labels exist to train, and how many examples each has.
fn positive_assignments(
    labels: &LabelRepository,
) -> Result<std::collections::HashMap<String, Vec<String>>> {
    Ok(labels
        .training_set(None)?
        .into_iter()
        .filter(|(_, examples)| !examples.positives.is_empty())
        .map(|(source, examples)| (source.path, examples.positives))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn training_defaults_to_settings_that_fit_the_head() {
        let options = TrainOptions::default();

        assert_eq!((options.epochs, options.learning_rate), (500, 0.01));
    }
}

//! Train the multi-label classifier on the tracks' label fits, measure
//! each label's readiness on held-out data, and save the model with its
//! verdicts.

use anyhow::Result;
use candle_core::Tensor;
use std::collections::BTreeSet;

use crate::catalog::training_labels::TrainingLabels;
use crate::catalog::CatalogRepository;
use crate::embedding::encoder::{ClapTextEncoder, cosine_similarity, describe_device, detect_device};
use crate::embedding::repository::EmbeddingRepository;
use crate::features::AudioFeatures;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::infra::progress::Progress;
use crate::modeling::classifier::{DEFAULT_WEIGHT_DECAY, MultiLabelClassifier};
use crate::modeling::errors::TrainingError;
use crate::modeling::evaluation::{self, EvalSample};
use crate::modeling::featurization::{FeatureStandardizer, RETAINED_GROUPS, build_feature_vector};
use crate::modeling::readiness::{self, ReadinessBar, ReadinessReport};
use crate::modeling::repository::ModelRepository;
use crate::modeling::trained_model::{ModelId, TrainedModel};

/// How to train.
#[derive(Debug, Clone)]
pub struct TrainOptions {
    pub labels: TrainingLabels,
    pub epochs: usize,
    pub learning_rate: f64,
    /// Also measure how well CLAP's text encoder alone matches each label.
    pub zero_shot_baseline: bool,
    /// Train on the fits as they stood at this time rather than now.
    pub as_of: Option<String>,
}

/// What a training run did and measured.
pub struct TrainOutcome {
    pub label_names: Vec<String>,
    /// Assigned examples per label, in `label_names` order.
    pub label_counts: Vec<usize>,
    /// Labeled tracks skipped for having no embedding.
    pub missing_embeddings: usize,
    /// Labeled tracks trained on their embedding alone, having no computed
    /// features.
    pub missing_features: usize,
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
        let catalog = CatalogRepository::new(self.db.conn());
        let assignments = options.labels.load(&catalog)?;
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
            .map(|name| assignments.values().flatten().filter(|l| *l == name).count())
            .collect();

        let track_ids: std::collections::HashMap<String, _> = catalog
            .audio_sources()?
            .into_iter()
            .map(|s| (s.path, s.id))
            .collect();
        for (path, labels) in &assignments {
            if let Some(&track_id) = track_ids.get(path) {
                for label in labels {
                    catalog.seed(track_id, label)?;
                }
            }
        }

        let as_of = match &options.as_of {
            Some(at) => catalog.normalize_time(at)?,
            None => catalog.now()?,
        };
        let historical = options.as_of.as_ref().map(|_| as_of.as_str());
        let dataset = self.training_samples(&label_names, historical)?;
        if dataset.missing_embeddings > 0 {
            progress.warn(&format!(
                "{} labeled tracks are missing embeddings. Run 'curria ingest' first.",
                dataset.missing_embeddings
            ));
        }
        if dataset.samples.is_empty() {
            return Err(TrainingError::NoEmbeddings);
        }
        // A missing analysis row is a coverage failure, not a kind of track:
        // it is reported so it can be fixed, and its computed block reads as
        // all-zero rather than being filled from the tracks that do have one.
        if dataset.missing_features > 0 {
            progress.warn(&format!(
                "{} labeled tracks have no computed audio features and will \
                 train on their embedding alone. Run 'curria analyze'.",
                dataset.missing_features
            ));
        }
        let samples = dataset.samples;
        progress.note(&format!(
            "Training on {} labeled tracks with embeddings",
            samples.len()
        ));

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
            readiness::DEFAULT_SCHEDULE_FRACTIONS,
            readiness::DEFAULT_CURVE_DRAWS,
            progress,
        ) {
            Ok(report) => Some(report),
            Err(e) => {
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
        let model_id = self.save(&model, readiness.as_ref(), &as_of)?;

        Ok(TrainOutcome {
            label_names,
            label_counts,
            missing_embeddings: dataset.missing_embeddings,
            missing_features: dataset.missing_features,
            trained_on: samples.len(),
            zero_shot,
            bar: self.bar,
            readiness,
            in_sample_accuracy,
            model_id,
            computed_dims,
            standardizer_fit_n,
        })
    }

    /// One example per track with a positive or negative fit for any of
    /// `label_names` (as of `as_of`, when given) and an embedding, built from
    /// its audio source, embedding and computed features — never its tags.
    /// Labels a track has no positive fit for are its zero targets, whether
    /// rejected explicitly or never rated.
    ///
    /// Each sample carries the *ingredients* of a feature vector:
    /// standardization cannot be fit until after the held-out split, so no
    /// vector is built here.
    fn training_samples(&self, label_names: &[String], as_of: Option<&str>) -> Result<TrainingSet> {
        let embeddings = EmbeddingRepository::new(self.db.conn());
        let features = FeatureRepository::new(self.db.conn());
        let mut set = TrainingSet::default();

        for (source, examples) in CatalogRepository::new(self.db.conn()).training_set(as_of)? {
            let in_scope = |labels: &[String]| labels.iter().any(|l| label_names.contains(l));
            if !in_scope(&examples.positives) && !in_scope(&examples.negatives) {
                continue;
            }
            let Some(embedding) = embeddings.mean_embedding(source.id)? else {
                set.missing_embeddings += 1;
                continue;
            };
            let computed = features.get(source.id)?;
            if computed.is_none() {
                set.missing_features += 1;
            }
            let multi_hot = label_names
                .iter()
                .map(|name| if examples.positives.contains(name) { 1.0 } else { 0.0 })
                .collect();
            set.samples.push(EvalSample {
                embedding,
                computed,
                labels: multi_hot,
                format: evaluation::format_of_path(&source.path),
                duration_secs: source.duration_secs,
            });
        }
        Ok(set)
    }

    /// Save the model, its label snapshot time and its readiness verdicts as
    /// one unit.
    fn save(
        &self,
        model: &TrainedModel,
        readiness: Option<&ReadinessReport>,
        as_of: &str,
    ) -> Result<ModelId> {
        let tx = self.db.transaction()?;
        let models = ModelRepository::new(&tx);
        let model_id = models.save(model)?;
        models.record_trained_as_of(model_id, as_of)?;
        if let Some(report) = readiness {
            models.save_readiness(model_id, &report.verdicts, &report.curves)?;
        }
        tx.commit()?;
        Ok(model_id)
    }
}

#[derive(Default)]
struct TrainingSet {
    samples: Vec<EvalSample>,
    missing_embeddings: usize,
    missing_features: usize,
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
        .flat_map(|s| build_feature_vector(&s.embedding, s.computed.as_ref(), standardizer))
        .collect();
    let labels: Vec<f32> = samples.iter().flat_map(|s| s.labels.clone()).collect();
    let feature_dim = features.len() / samples.len();

    let head = MultiLabelClassifier::new(feature_dim, num_labels, device)?;
    let features = Tensor::from_vec(features, &[samples.len(), feature_dim], device)?;
    let labels = Tensor::from_vec(labels, &[samples.len(), num_labels], device)?;
    let accuracies = head.train(
        &features,
        &labels,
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
            .map(|(i, label)| (i, cosine_similarity(&sample.embedding, label)))
            .fold((0, f32::NEG_INFINITY), |best, next| if next.1 > best.1 { next } else { best })
            .0;
        for (i, &carried) in sample.labels.iter().enumerate() {
            if carried >= 0.5 {
                total[i] += 1;
                if i == best {
                    correct[i] += 1;
                }
            }
        }
    }

    Ok(correct
        .iter()
        .zip(&total)
        .map(|(&c, &t)| if t > 0 { c as f64 / t as f64 } else { 0.0 })
        .collect())
}

use anyhow::{Context, Result, bail};
use candle_core::{DType, Device, Tensor};
use candle_nn::{Init, Linear, Module, Optimizer, VarBuilder, VarMap, linear, ops};

use crate::catalog::Example;
use crate::infra::progress::Progress;
use crate::modeling::errors::TrainingError;

/// Weight decay applied to the linear head by default.
///
/// The head is fit on a few hundred examples with no other regularization, so
/// a non-zero weight decay keeps the train/held-out gap from widening as
/// feature dimensions are added (task 8.8). The measurement harness in
/// `examples/feature_integration.rs` overrides it to sweep the setting.
pub const DEFAULT_WEIGHT_DECAY: f64 = 0.01;

/// What a partly example teaches: halfway between a negative and a positive.
/// A guess, since no partly ratings existed to measure it on.
const PARTLY_TARGET: f32 = 0.5;

/// What each (sample, label) pair teaches, as `[samples, labels]` tensors.
pub struct TrainingTargets {
    values: Tensor,
    /// 1 for a pair that is an example, 0 for one left out of the fit.
    weights: Tensor,
    /// 1 for a positive or negative example, which a prediction can be right
    /// or wrong about.
    clear: Tensor,
}

impl TrainingTargets {
    /// One row per sample, holding its role for each label or `None` to leave
    /// the pair out.
    pub fn new(rows: &[&[Option<Example>]], num_labels: usize, device: &Device) -> Result<Self> {
        let column = |value: fn(Option<Example>) -> f32| -> Result<Tensor> {
            let values: Vec<f32> = rows
                .iter()
                .copied()
                .flatten()
                .map(|&role| value(role))
                .collect();
            Ok(Tensor::from_vec(values, &[rows.len(), num_labels], device)?)
        };
        Ok(Self {
            values: column(target)?,
            weights: column(|role| f32::from(role.is_some()))?,
            clear: column(|role| {
                f32::from(matches!(role, Some(Example::Positive | Example::Negative)))
            })?,
        })
    }
}

fn target(role: Option<Example>) -> f32 {
    match role {
        Some(Example::Positive) => 1.0,
        Some(Example::Partly) => PARTLY_TARGET,
        Some(Example::Negative) | None => 0.0,
    }
}

/// Multi-label sigmoid classifier.
pub struct MultiLabelClassifier {
    linear: Linear,
    var_map: VarMap,
    num_labels: usize,
    device: Device,
}

impl MultiLabelClassifier {
    /// Create an untrained classifier over `feature_dim` inputs.
    ///
    /// Weights start at zero, not at random, so the same examples always
    /// train the same model. A single linear layer has no symmetry that a
    /// random start would need to break.
    pub fn new(feature_dim: usize, num_labels: usize, device: &Device) -> Result<Self> {
        let var_map = VarMap::new();
        let vb = VarBuilder::from_varmap(&var_map, DType::F32, device).pp("classifier");
        let zero = Init::Const(0.0);
        let linear = Linear::new(
            vb.get_with_hints((num_labels, feature_dim), "weight", zero)?,
            Some(vb.get_with_hints(num_labels, "bias", zero)?),
        );

        Ok(Self {
            linear,
            var_map,
            num_labels,
            device: device.clone(),
        })
    }

    /// Load a classifier from serialized weights and label map.
    ///
    /// `feature_dim` must be the width the weights were trained at. It is
    /// recovered from the persisted feature layout rather than assumed, so a
    /// model trained before a feature group was added fails loudly on the size
    /// check below instead of silently reinterpreting its own weights.
    pub fn from_weights(
        weights_data: &[u8],
        feature_dim: usize,
        num_labels: usize,
        device: &Device,
    ) -> Result<Self> {
        let mut var_map = VarMap::new();
        let vb = VarBuilder::from_varmap(&var_map, DType::F32, device);
        let linear = linear(feature_dim, num_labels, vb.pp("classifier"))?;
        let weight_values: Vec<f32> = weights_data
            .as_chunks::<4>()
            .0
            .iter()
            .map(|&bytes| f32::from_le_bytes(bytes))
            .collect();

        let weight_size = feature_dim * num_labels;
        let bias_size = num_labels;

        if weight_values.len() != weight_size + bias_size {
            bail!(
                "Weight data size mismatch: expected {}, got {}",
                weight_size + bias_size,
                weight_values.len()
            );
        }

        let weight_tensor = Tensor::from_vec(
            weight_values[..weight_size].to_vec(),
            &[num_labels, feature_dim],
            device,
        )?;
        let bias_tensor =
            Tensor::from_vec(weight_values[weight_size..].to_vec(), &[num_labels], device)?;

        var_map.set_one("classifier.weight", weight_tensor)?;
        var_map.set_one("classifier.bias", bias_tensor)?;

        Ok(Self {
            linear,
            var_map,
            num_labels,
            device: device.clone(),
        })
    }

    /// Run forward pass: linear → sigmoid, returning per-label confidence scores.
    pub fn predict(&self, features: &Tensor) -> Result<Tensor> {
        let logits = self.linear.forward(features)?;
        let probs = ops::sigmoid(&logits)?;
        Ok(probs)
    }

    /// Train the classifier on labeled data, updating this instance's weights
    /// in place so they can be serialized afterwards. Pairs `targets` leaves
    /// out have no influence on the fit.
    ///
    /// Returns per-label accuracy on the training data's clear examples.
    pub fn train(
        &self,
        features: &Tensor,
        targets: &TrainingTargets,
        epochs: usize,
        learning_rate: f64,
        weight_decay: f64,
        progress: &dyn Progress,
    ) -> Result<Vec<f64>> {
        let mut optimizer = candle_nn::AdamW::new(
            self.var_map.all_vars(),
            candle_nn::ParamsAdamW {
                lr: learning_rate,
                weight_decay,
                ..Default::default()
            },
        )?;

        let labels = &targets.values;
        let total_weight = targets.weights.sum_all()?;
        let num_samples = features.dims()[0];
        progress.note(&format!(
            "Training classifier: {} samples, {} labels, {} epochs",
            num_samples, self.num_labels, epochs
        ));

        for epoch in 0..epochs {
            if progress.is_cancelled() {
                return Err(TrainingError::Cancelled.into());
            }
            let logits = self.linear.forward(features)?;
            let probs = ops::sigmoid(&logits)?;

            // Binary cross-entropy loss
            let ones = Tensor::ones_like(&probs)?;
            let eps = Tensor::full(1e-7f32, probs.shape(), &self.device)?;
            let loss = {
                let log_p = (&probs + &eps)?.log()?;
                let log_1_p = ((&ones - &probs)? + &eps)?.log()?;
                let bce = (labels * &log_p)? + &((&ones - labels)? * &log_1_p)?;
                ((bce?.neg()? * &targets.weights)?.sum_all()? / &total_weight)?
            };

            optimizer.backward_step(&loss)?;

            if (epoch + 1) % 10 == 0 || epoch == 0 {
                let loss_val: f32 = loss.to_scalar()?;
                progress.note(&format!(
                    "  Epoch {}/{}: loss = {:.4}",
                    epoch + 1,
                    epochs,
                    loss_val
                ));
            }
        }

        // Compute per-label accuracy
        let final_logits = self.linear.forward(features)?;
        let final_probs = ops::sigmoid(&final_logits)?;
        let predictions = final_probs.ge(0.5f32)?;
        let labels_bool = labels.ge(0.5f32)?;
        let correct = (predictions.eq(&labels_bool)?.to_dtype(DType::F32)? * &targets.clear)?;

        let mut accuracies = Vec::new();
        for label_idx in 0..self.num_labels {
            let right: f32 = correct.narrow(1, label_idx, 1)?.sum_all()?.to_scalar()?;
            let clear: f32 = targets
                .clear
                .narrow(1, label_idx, 1)?
                .sum_all()?
                .to_scalar()?;
            accuracies.push(f64::from(right / clear.max(1.0)));
        }

        Ok(accuracies)
    }

    /// The linear head's weights and bias, flattened.
    ///
    /// Weights are returned in row-major order over `[num_labels][feature_dim]`,
    /// so the entry for label `l` and feature `f` is `weights[l * feature_dim + f]`.
    /// Exposed for feature attribution: for a linear head, a feature's
    /// contribution to a label's logit is exactly `weight × value`, and that is
    /// the whole story — no second-order terms to hide behind.
    pub fn linear_weights(&self) -> Result<(Vec<f32>, Vec<f32>)> {
        let weights = self.linear.weight().flatten_all()?.to_vec1::<f32>()?;
        let bias = self
            .linear
            .bias()
            .context("Classifier has no bias")?
            .flatten_all()?
            .to_vec1::<f32>()?;
        Ok((weights, bias))
    }

    /// The device the weights live on.
    pub fn device(&self) -> &Device {
        &self.device
    }

    /// Serialize the classifier weights to bytes.
    pub fn serialize_weights(&self) -> Result<Vec<u8>> {
        let weight = self.linear.weight().flatten_all()?.to_vec1::<f32>()?;
        let bias = self
            .linear
            .bias()
            .context("Classifier has no bias")?
            .flatten_all()?
            .to_vec1::<f32>()?;

        let mut bytes = Vec::with_capacity((weight.len() + bias.len()) * 4);
        for v in weight.iter().chain(bias.iter()) {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::encoder::EMBEDDING_DIM;

    /// Build a trivially separable two-label dataset: label 0 fires when the
    /// first embedding dimension is positive, label 1 when it is negative.
    fn synthetic_dataset(device: &Device) -> Result<(Tensor, TrainingTargets)> {
        let samples = 40;
        let mut features = Vec::with_capacity(samples * EMBEDDING_DIM);
        let mut roles: Vec<&[Option<Example>]> = Vec::with_capacity(samples);

        for i in 0..samples {
            let positive = i % 2 == 0;
            let mut row = vec![0.0f32; EMBEDDING_DIM];
            row[0] = if positive { 1.0 } else { -1.0 };
            features.extend_from_slice(&row);
            roles.push(if positive { &[YES, NO] } else { &[NO, YES] });
        }

        Ok((
            Tensor::from_vec(features, &[samples, EMBEDDING_DIM], device)?,
            TrainingTargets::new(&roles, 2, device)?,
        ))
    }

    const YES: Option<Example> = Some(Example::Positive);
    const PARTLY: Option<Example> = Some(Example::Partly);
    const NO: Option<Example> = Some(Example::Negative);

    /// A one-label classifier trained on one-feature samples.
    fn trained_on(samples: &[(f32, Option<Example>)]) -> MultiLabelClassifier {
        let device = Device::Cpu;
        let features: Vec<f32> = samples.iter().map(|(feature, _)| *feature).collect();
        let roles: Vec<[Option<Example>; 1]> = samples.iter().map(|(_, role)| [*role]).collect();
        let rows: Vec<&[Option<Example>]> = roles.iter().map(|row| row.as_slice()).collect();
        let classifier = MultiLabelClassifier::new(1, 1, &device).unwrap();
        classifier
            .train(
                &Tensor::from_vec(features, &[samples.len(), 1], &device).unwrap(),
                &TrainingTargets::new(&rows, 1, &device).unwrap(),
                500,
                0.05,
                0.0,
                &crate::infra::progress::NoProgress,
            )
            .unwrap();
        classifier
    }

    fn prediction(classifier: &MultiLabelClassifier, feature: f32) -> f32 {
        let features = Tensor::from_vec(vec![feature], &[1, 1], &Device::Cpu).unwrap();
        classifier
            .predict(&features)
            .unwrap()
            .flatten_all()
            .unwrap()
            .to_vec1::<f32>()
            .unwrap()[0]
    }

    #[test]
    fn a_partly_example_is_predicted_between_a_no_and_a_yes() {
        let classifier = trained_on(&[(-1.0, NO), (0.0, PARTLY), (1.0, YES)]);

        let (no, partly, yes) = (
            prediction(&classifier, -1.0),
            prediction(&classifier, 0.0),
            prediction(&classifier, 1.0),
        );

        assert!(no < 0.2 && yes > 0.8, "no {no}, yes {yes}");
        assert!((partly - 0.5).abs() < 0.1, "partly {partly}");
    }

    #[test]
    fn a_pair_left_out_does_not_change_the_fit() {
        let without = trained_on(&[(-1.0, NO), (1.0, YES)]);
        let with_left_out = trained_on(&[(-1.0, NO), (1.0, YES), (0.8, None)]);

        assert_eq!(
            without.serialize_weights().unwrap(),
            with_left_out.serialize_weights().unwrap()
        );
    }

    /// Training must mutate the classifier that gets serialized, and a
    /// round-trip through `serialize_weights`/`from_weights` must preserve
    /// predictions. A previous version trained a throwaway copy of the layer
    /// and persisted the untrained random weights instead.
    #[test]
    fn training_updates_serialized_weights() -> Result<()> {
        let device = Device::Cpu;
        let (features, labels) = synthetic_dataset(&device)?;

        let classifier = MultiLabelClassifier::new(EMBEDDING_DIM, 2, &device)?;
        let before = classifier.serialize_weights()?;
        let accuracies = classifier.train(
            &features,
            &labels,
            300,
            0.05,
            0.0,
            &crate::infra::progress::NoProgress,
        )?;
        let after = classifier.serialize_weights()?;

        assert_ne!(
            before, after,
            "serialized weights did not change after training"
        );
        for acc in &accuracies {
            assert!(*acc > 0.9, "separable data should train cleanly, got {acc}");
        }

        // Reloading the saved weights must reproduce the trained predictions.
        let reloaded = MultiLabelClassifier::from_weights(&after, EMBEDDING_DIM, 2, &device)?;
        let original = classifier
            .predict(&features)?
            .flatten_all()?
            .to_vec1::<f32>()?;
        let restored = reloaded
            .predict(&features)?
            .flatten_all()?
            .to_vec1::<f32>()?;
        for (a, b) in original.iter().zip(restored.iter()) {
            assert!(
                (a - b).abs() < 1e-5,
                "prediction mismatch after reload: {a} vs {b}"
            );
        }

        // And it must actually discriminate the two classes.
        assert!(original[0] > 0.5 && original[1] < 0.5);

        Ok(())
    }

    struct Cancelled;

    impl Progress for Cancelled {
        fn is_cancelled(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_cancelled_training_stops_with_cancelled() -> Result<()> {
        let device = Device::Cpu;
        let (features, labels) = synthetic_dataset(&device)?;
        let classifier = MultiLabelClassifier::new(EMBEDDING_DIM, 2, &device)?;

        let error = classifier
            .train(&features, &labels, 300, 0.05, 0.0, &Cancelled)
            .unwrap_err();

        assert!(matches!(
            error.downcast_ref(),
            Some(TrainingError::Cancelled)
        ));
        Ok(())
    }
}

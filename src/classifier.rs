use anyhow::{Context, Result, bail};
use candle_core::{DType, Device, Tensor};
use candle_nn::{Linear, Module, Optimizer, VarBuilder, VarMap, linear, ops};

use crate::embeddings::EMBEDDING_DIM;

/// Total feature dimension.
///
/// The classifier consumes audio-derived values only. A feature may enter the
/// model only if it is available for every file by construction; tag-derived
/// fields have coverage determined by file provenance, so they can never
/// satisfy that and are excluded entirely (see `design.md` D1).
pub const FEATURE_DIM: usize = EMBEDDING_DIM;

/// Multi-label sigmoid classifier.
pub struct MultiLabelClassifier {
    linear: Linear,
    var_map: VarMap,
    num_labels: usize,
    device: Device,
}

impl MultiLabelClassifier {
    /// Create a new classifier with random weights.
    pub fn new(num_labels: usize, device: &Device) -> Result<Self> {
        let var_map = VarMap::new();
        let vb = VarBuilder::from_varmap(&var_map, DType::F32, device);
        let linear = linear(FEATURE_DIM, num_labels, vb.pp("classifier"))?;

        Ok(Self {
            linear,
            var_map,
            num_labels,
            device: device.clone(),
        })
    }

    /// Load a classifier from serialized weights and label map.
    pub fn from_weights(
        weights_data: &[u8],
        num_labels: usize,
        device: &Device,
    ) -> Result<Self> {
        let mut var_map = VarMap::new();
        let vb = VarBuilder::from_varmap(&var_map, DType::F32, device);
        let linear = linear(FEATURE_DIM, num_labels, vb.pp("classifier"))?;
        let weight_values: Vec<f32> = weights_data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let weight_size = FEATURE_DIM * num_labels;
        let bias_size = num_labels;

        if weight_values.len() != weight_size + bias_size {
            bail!(
                "Weight data size mismatch: expected {}, got {}",
                weight_size + bias_size,
                weight_values.len()
            );
        }

        let weight_tensor =
            Tensor::from_vec(weight_values[..weight_size].to_vec(), &[num_labels, FEATURE_DIM], device)?;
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
    /// in place so they can be serialized afterwards.
    ///
    /// Returns per-label accuracy on the training data.
    pub fn train(
        &self,
        features: &Tensor,
        labels: &Tensor,
        epochs: usize,
        learning_rate: f64,
    ) -> Result<Vec<f64>> {
        let mut optimizer =
            candle_nn::AdamW::new(self.var_map.all_vars(), candle_nn::ParamsAdamW {
                lr: learning_rate,
                ..Default::default()
            })?;

        let num_samples = features.dims()[0];
        eprintln!("Training classifier: {} samples, {} labels, {} epochs",
            num_samples, self.num_labels, epochs);

        for epoch in 0..epochs {
            let logits = self.linear.forward(features)?;
            let probs = ops::sigmoid(&logits)?;

            // Binary cross-entropy loss
            let ones = Tensor::ones_like(&probs)?;
            let eps = Tensor::full(1e-7f32, probs.shape(), &self.device)?;
            let loss = {
                let log_p = (&probs + &eps)?.log()?;
                let log_1_p = ((&ones - &probs)? + &eps)?.log()?;
                let bce = (labels * &log_p)? + &((&ones - labels)? * &log_1_p)?;
                bce?.neg()?.mean_all()?
            };

            optimizer.backward_step(&loss)?;

            if (epoch + 1) % 10 == 0 || epoch == 0 {
                let loss_val: f32 = loss.to_scalar()?;
                eprintln!("  Epoch {}/{}: loss = {:.4}", epoch + 1, epochs, loss_val);
            }
        }

        // Compute per-label accuracy
        let final_logits = self.linear.forward(features)?;
        let final_probs = ops::sigmoid(&final_logits)?;
        let predictions = final_probs.ge(0.5f32)?;
        let labels_bool = labels.ge(0.5f32)?;
        let correct = predictions.eq(&labels_bool)?.to_dtype(DType::F32)?;

        let mut accuracies = Vec::new();
        for label_idx in 0..self.num_labels {
            let col = correct.narrow(1, label_idx, 1)?.mean_all()?;
            let acc: f32 = col.to_scalar()?;
            accuracies.push(acc as f64);
        }

        Ok(accuracies)
    }

    /// Serialize the classifier weights to bytes.
    pub fn serialize_weights(&self) -> Result<Vec<u8>> {
        let weight = self.linear.weight().flatten_all()?.to_vec1::<f32>()?;
        let bias = self.linear.bias()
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

/// Build a feature vector from a CLAP embedding.
///
/// The vector is the embedding and nothing else. No tag-derived value, and no
/// indicator of whether a tag was present, may be added here: tag
/// availability in this library is determined by container format, which
/// correlates with the labels, so any such value is a provenance shortcut
/// rather than a musical feature.
pub fn build_feature_vector(embedding: &[f32]) -> Vec<f32> {
    embedding.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a trivially separable two-label dataset: label 0 fires when the
    /// first embedding dimension is positive, label 1 when it is negative.
    fn synthetic_dataset(device: &Device) -> Result<(Tensor, Tensor)> {
        let samples = 40;
        let mut features = Vec::with_capacity(samples * FEATURE_DIM);
        let mut labels: Vec<f32> = Vec::with_capacity(samples * 2);

        for i in 0..samples {
            let positive = i % 2 == 0;
            let mut row = vec![0.0f32; FEATURE_DIM];
            row[0] = if positive { 1.0 } else { -1.0 };
            features.extend_from_slice(&row);
            labels.extend_from_slice(if positive { &[1.0f32, 0.0] } else { &[0.0f32, 1.0] });
        }

        Ok((
            Tensor::from_vec(features, &[samples, FEATURE_DIM], device)?,
            Tensor::from_vec(labels, &[samples, 2], device)?,
        ))
    }

    /// Training must mutate the classifier that gets serialized, and a
    /// round-trip through `serialize_weights`/`from_weights` must preserve
    /// predictions. A previous version trained a throwaway copy of the layer
    /// and persisted the untrained random weights instead.
    #[test]
    fn training_updates_serialized_weights() -> Result<()> {
        let device = Device::Cpu;
        let (features, labels) = synthetic_dataset(&device)?;

        let classifier = MultiLabelClassifier::new(2, &device)?;
        let before = classifier.serialize_weights()?;
        let accuracies = classifier.train(&features, &labels, 300, 0.05)?;
        let after = classifier.serialize_weights()?;

        assert_ne!(before, after, "serialized weights did not change after training");
        for acc in &accuracies {
            assert!(*acc > 0.9, "separable data should train cleanly, got {acc}");
        }

        // Reloading the saved weights must reproduce the trained predictions.
        let reloaded = MultiLabelClassifier::from_weights(&after, 2, &device)?;
        let original = classifier.predict(&features)?.flatten_all()?.to_vec1::<f32>()?;
        let restored = reloaded.predict(&features)?.flatten_all()?.to_vec1::<f32>()?;
        for (a, b) in original.iter().zip(restored.iter()) {
            assert!((a - b).abs() < 1e-5, "prediction mismatch after reload: {a} vs {b}");
        }

        // And it must actually discriminate the two classes.
        assert!(original[0] > 0.5 && original[1] < 0.5);

        Ok(())
    }
}

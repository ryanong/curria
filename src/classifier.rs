use anyhow::{Context, Result, bail};
use candle_core::{DType, Device, Tensor};
use candle_nn::{Linear, Module, Optimizer, VarBuilder, VarMap, linear, ops};

use crate::embeddings::EMBEDDING_DIM;

/// Number of additional metadata features (BPM normalized + 24 key one-hot).
pub const METADATA_FEATURES: usize = 25;

/// Total feature dimension = CLAP embedding + metadata features.
pub const FEATURE_DIM: usize = EMBEDDING_DIM + METADATA_FEATURES;

/// Multi-label sigmoid classifier.
pub struct MultiLabelClassifier {
    linear: Linear,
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

    /// Train the classifier on labeled data.
    ///
    /// Returns per-label accuracy after training.
    pub fn train(
        &self,
        features: &Tensor,
        labels: &Tensor,
        epochs: usize,
        learning_rate: f64,
    ) -> Result<Vec<f64>> {
        let var_map = VarMap::new();
        let vb = VarBuilder::from_varmap(&var_map, DType::F32, &self.device);
        let linear = linear(FEATURE_DIM, self.num_labels, vb.pp("classifier"))?;

        let mut optimizer =
            candle_nn::AdamW::new(var_map.all_vars(), candle_nn::ParamsAdamW {
                lr: learning_rate,
                ..Default::default()
            })?;

        let num_samples = features.dims()[0];
        eprintln!("Training classifier: {} samples, {} labels, {} epochs",
            num_samples, self.num_labels, epochs);

        for epoch in 0..epochs {
            let logits = linear.forward(features)?;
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
        let final_logits = linear.forward(features)?;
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

/// Build a feature vector from a CLAP embedding and optional track metadata.
pub fn build_feature_vector(
    embedding: &[f32],
    bpm: Option<f64>,
    key: Option<&str>,
) -> Vec<f32> {
    let mut features = Vec::with_capacity(FEATURE_DIM);

    // CLAP embedding (512-d)
    features.extend_from_slice(embedding);

    // Normalized BPM (0-1 range, assuming 60-200 BPM range)
    let bpm_normalized = bpm
        .map(|b| ((b - 60.0) / 140.0).clamp(0.0, 1.0) as f32)
        .unwrap_or(0.5); // default to mid-range
    features.push(bpm_normalized);

    // One-hot encode musical key (24 dims: 12 semitones x 2 modes)
    let key_onehot = encode_musical_key(key);
    features.extend_from_slice(&key_onehot);

    features
}

/// One-hot encode a musical key string into 24 dimensions.
/// Format: C, C#, D, D#, E, F, F#, G, G#, A, A#, B × (major, minor)
fn encode_musical_key(key: Option<&str>) -> [f32; 24] {
    let mut onehot = [0.0f32; 24];

    let Some(key) = key else {
        return onehot;
    };

    let key_upper = key.to_uppercase();
    let is_minor = key_upper.contains('M') && !key_upper.contains("MAJ");

    let note_names = [
        "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
    ];
    // Also handle flat notation
    let flat_to_sharp = [
        ("DB", "C#"), ("EB", "D#"), ("FB", "E"), ("GB", "F#"),
        ("AB", "G#"), ("BB", "A#"), ("CB", "B"),
    ];

    // Extract just the note name (A-G, optionally followed by # or b)
    // Strip mode suffixes like "m", "min", "maj"
    let note_part: String = {
        let mut chars = key_upper.chars().peekable();
        let mut note = String::new();
        if let Some(first) = chars.next() {
            if first.is_alphabetic() && "ABCDEFG".contains(first) {
                note.push(first);
                if let Some(&second) = chars.peek() {
                    if second == '#' {
                        note.push('#');
                    } else if second == 'B' {
                        // Check if this forms a valid flat (e.g., DB, EB, GB, AB, BB, CB, FB)
                        let candidate = format!("{}B", first);
                        if flat_to_sharp.iter().any(|(flat, _)| *flat == candidate) {
                            note.push('B');
                        }
                    }
                }
            }
        }
        note
    };

    // Convert flats to sharps
    let normalized_note = flat_to_sharp
        .iter()
        .find(|(flat, _)| *flat == note_part)
        .map(|(_, sharp)| sharp.to_string())
        .unwrap_or(note_part);

    if let Some(idx) = note_names.iter().position(|n| *n == normalized_note) {
        let offset = if is_minor { 12 } else { 0 };
        onehot[idx + offset] = 1.0;
    }

    onehot
}

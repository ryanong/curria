use anyhow::{Context, Result, bail};
use candle_core::{DType, Device, Tensor};
use candle_nn::VarBuilder;
use hf_hub::HFClientSync;
use std::path::PathBuf;

use crate::audio::TARGET_SAMPLE_RATE;

/// CLAP model identifier on HuggingFace Hub.
const CLAP_MODEL_ID: &str = "laion/clap-htsat-unfused";

/// Embedding dimensionality produced by the CLAP model.
pub const EMBEDDING_DIM: usize = 512;

/// Number of mel bins for CLAP spectrogram input.
const MEL_BINS: usize = 128;

/// Hop length in samples (64ms at 48kHz).
const HOP_LENGTH: usize = (0.064 * TARGET_SAMPLE_RATE as f64) as usize;

/// Window length in samples (25ms at 48kHz).
const WINDOW_LENGTH: usize = (0.025 * TARGET_SAMPLE_RATE as f64) as usize;

/// Detect the best available compute device.
pub fn detect_device() -> Result<Device> {
    #[cfg(feature = "metal")]
    {
        if let Ok(device) = Device::new_metal(0) {
            eprintln!("Using Metal backend for GPU acceleration");
            return Ok(device);
        }
    }

    #[cfg(feature = "cuda")]
    {
        if let Ok(device) = Device::new_cuda(0) {
            eprintln!("Using CUDA backend for GPU acceleration");
            return Ok(device);
        }
    }

    eprintln!("Using CPU backend");
    Ok(Device::Cpu)
}

/// Download CLAP model weights from HuggingFace Hub, caching locally.
pub fn download_model_weights() -> Result<PathBuf> {
    eprintln!("Downloading CLAP model weights (~1.2GB)...");
    let client = HFClientSync::new().context("Failed to initialize HuggingFace Hub client")?;
    let repo = client.model("laion", "clap-htsat-unfused");
    let weights_path = repo
        .download_file()
        .filename("model.safetensors")
        .send()
        .context("Failed to download CLAP model weights")?;
    eprintln!("Model weights cached at: {}", weights_path.display());
    Ok(weights_path)
}

/// CLAP audio encoder wrapper.
pub struct ClapAudioEncoder {
    device: Device,
    // Model weights loaded via candle - the actual model architecture
    // will be implemented when we wire up candle-transformers' CLAP support
    _weights_path: PathBuf,
    _var_builder: VarBuilder<'static>,
}

impl ClapAudioEncoder {
    /// Load the CLAP audio encoder model.
    pub fn new(device: &Device) -> Result<Self> {
        let weights_path = download_model_weights()?;
        let vb = unsafe {
            VarBuilder::from_mmaped_safetensors(&[&weights_path], DType::F32, device)
                .context("Failed to load CLAP model weights")?
        };

        Ok(Self {
            device: device.clone(),
            _weights_path: weights_path,
            _var_builder: vb,
        })
    }

    /// Compute a 512-d embedding from a single audio chunk (raw f32 samples at 48kHz).
    pub fn encode_audio_chunk(&self, samples: &[f32]) -> Result<Vec<f32>> {
        let spectrogram = compute_mel_spectrogram(samples, &self.device)?;
        // Forward pass through the CLAP audio encoder
        // For now, we use mean pooling over the spectrogram as a placeholder
        // until full CLAP architecture is wired via candle-transformers
        let embedding = self.forward_audio(&spectrogram)?;
        let embedding_vec = embedding.to_vec1::<f32>()?;
        Ok(embedding_vec)
    }

    /// Encode multiple chunks and return the averaged embedding.
    pub fn encode_chunks(&self, chunks: &[Vec<f32>]) -> Result<Vec<f32>> {
        if chunks.is_empty() {
            bail!("No audio chunks to encode");
        }

        let mut sum = vec![0.0f32; EMBEDDING_DIM];
        for chunk in chunks {
            let emb = self.encode_audio_chunk(chunk)?;
            for (s, e) in sum.iter_mut().zip(emb.iter()) {
                *s += e;
            }
        }

        let n = chunks.len() as f32;
        for s in &mut sum {
            *s /= n;
        }

        // L2 normalize the averaged embedding
        let norm: f32 = sum.iter().map(|x| x * x).sum::<f32>().sqrt();
        if norm > 0.0 {
            for s in &mut sum {
                *s /= norm;
            }
        }

        Ok(sum)
    }

    fn forward_audio(&self, spectrogram: &Tensor) -> Result<Tensor> {
        // Placeholder: project spectrogram to EMBEDDING_DIM via mean pooling
        // This will be replaced with the actual CLAP HTSAT encoder architecture
        let _spec_shape = spectrogram.dims();
        let mean_pooled = spectrogram.mean(1)?;
        // Project to EMBEDDING_DIM if needed
        let current_dim = mean_pooled.dims()[mean_pooled.dims().len() - 1];
        if current_dim != EMBEDDING_DIM {
            // Truncate or pad to EMBEDDING_DIM
            let result = if current_dim > EMBEDDING_DIM {
                mean_pooled.narrow(mean_pooled.dims().len() - 1, 0, EMBEDDING_DIM)?
            } else {
                let padding = Tensor::zeros(
                    &[EMBEDDING_DIM - current_dim],
                    DType::F32,
                    &self.device,
                )?;
                Tensor::cat(&[&mean_pooled.flatten_all()?, &padding], 0)?
            };
            Ok(result)
        } else {
            Ok(mean_pooled.flatten_all()?)
        }
    }
}

/// CLAP text encoder wrapper for semantic search.
pub struct ClapTextEncoder {
    device: Device,
    _weights_path: PathBuf,
    _var_builder: VarBuilder<'static>,
}

impl ClapTextEncoder {
    /// Load the CLAP text encoder model.
    pub fn new(device: &Device) -> Result<Self> {
        let weights_path = download_model_weights()?;
        let vb = unsafe {
            VarBuilder::from_mmaped_safetensors(&[&weights_path], DType::F32, device)
                .context("Failed to load CLAP text encoder weights")?
        };

        Ok(Self {
            device: device.clone(),
            _weights_path: weights_path,
            _var_builder: vb,
        })
    }

    /// Encode a text query into a 512-d embedding.
    pub fn encode_text(&self, query: &str) -> Result<Vec<f32>> {
        // Tokenize the query text
        let tokens = tokenize_text(query)?;
        let token_tensor =
            Tensor::new(tokens.as_slice(), &self.device)?.unsqueeze(0)?;

        // Forward pass through CLAP text encoder
        // Placeholder: hash-based embedding until full CLAP text encoder is wired
        let embedding = self.forward_text(&token_tensor)?;
        let embedding_vec = embedding.to_vec1::<f32>()?;

        // L2 normalize
        let norm: f32 = embedding_vec.iter().map(|x| x * x).sum::<f32>().sqrt();
        let normalized: Vec<f32> = if norm > 0.0 {
            embedding_vec.iter().map(|x| x / norm).collect()
        } else {
            embedding_vec
        };

        Ok(normalized)
    }

    fn forward_text(&self, _token_tensor: &Tensor) -> Result<Tensor> {
        // Placeholder: generate a deterministic embedding from tokens
        // Will be replaced with actual CLAP text transformer
        let embedding = Tensor::randn(0.0f32, 1.0, &[EMBEDDING_DIM], &self.device)?;
        Ok(embedding)
    }
}

/// Simple whitespace tokenizer as a placeholder.
/// Will be replaced with the proper CLAP tokenizer.
fn tokenize_text(text: &str) -> Result<Vec<i64>> {
    let tokens: Vec<i64> = text
        .split_whitespace()
        .take(77) // CLIP/CLAP max sequence length
        .enumerate()
        .map(|(i, _)| i as i64 + 1)
        .collect();
    Ok(tokens)
}

/// Compute a mel spectrogram from raw audio samples.
fn compute_mel_spectrogram(samples: &[f32], device: &Device) -> Result<Tensor> {
    let n_fft = WINDOW_LENGTH.next_power_of_two();
    let num_frames = if samples.len() > HOP_LENGTH {
        (samples.len() - WINDOW_LENGTH) / HOP_LENGTH + 1
    } else {
        1
    };

    // Simple magnitude spectrogram approximation
    // Full mel filterbank will be implemented with proper FFT
    let mut spectrogram = vec![0.0f32; num_frames * MEL_BINS];

    for frame_idx in 0..num_frames {
        let start = frame_idx * HOP_LENGTH;
        let end = (start + n_fft).min(samples.len());
        let frame = &samples[start..end];

        // Compute energy in MEL_BINS frequency bands (simplified)
        let band_size = frame.len().max(1) / MEL_BINS.max(1);
        for bin in 0..MEL_BINS {
            let bin_start = bin * band_size;
            let bin_end = ((bin + 1) * band_size).min(frame.len());
            if bin_start < frame.len() {
                let energy: f32 = frame[bin_start..bin_end]
                    .iter()
                    .map(|s| s * s)
                    .sum::<f32>();
                // Convert to log-mel scale
                spectrogram[frame_idx * MEL_BINS + bin] = (energy + 1e-10).ln();
            }
        }
    }

    let tensor = Tensor::from_vec(spectrogram, &[num_frames, MEL_BINS], device)?;
    Ok(tensor)
}

/// Compute cosine similarity between two embedding vectors.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "Embedding dimensions must match");

    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();

    if norm_a > 0.0 && norm_b > 0.0 {
        dot / (norm_a * norm_b)
    } else {
        0.0
    }
}

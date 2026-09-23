//! CLAP (Contrastive Language-Audio Pretraining) encoders.
//!
//! Audio and text are embedded into the same 512-d space by the ONNX exports of
//! `laion/clap-htsat-unfused` (hosted as `Xenova/clap-htsat-unfused`), so a
//! natural-language query can be compared to a track with cosine similarity.

use anyhow::{Context, Result, bail};
use candle_core::Device;
use hf_hub::HFClientSync;
use ort::session::Session;
use ort::value::Tensor;
use std::cell::RefCell;
use std::path::PathBuf;

use crate::mel::{MelExtractor, N_MELS, fit_waveform};

/// HuggingFace repo holding the ONNX CLAP exports.
const CLAP_REPO_OWNER: &str = "Xenova";
const CLAP_REPO_NAME: &str = "clap-htsat-unfused";

/// Model files within that repo.
const AUDIO_MODEL_FILE: &str = "onnx/audio_model.onnx";
const TEXT_MODEL_FILE: &str = "onnx/text_model.onnx";
const TOKENIZER_FILE: &str = "tokenizer.json";

/// Embedding dimensionality produced by the CLAP projection heads.
pub const EMBEDDING_DIM: usize = 512;

/// Number of samples the audio branch consumes per chunk (10 s at 48 kHz).
pub const CHUNK_SAMPLES: usize = 480_000;

/// Detect the best available compute device for the classifier head (candle).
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

/// Download a file from the CLAP ONNX repo, using the local HF cache.
fn download(filename: &str) -> Result<PathBuf> {
    let client = HFClientSync::new().context("Failed to initialize HuggingFace Hub client")?;
    let repo = client.model(CLAP_REPO_OWNER, CLAP_REPO_NAME);
    repo.download_file()
        .filename(filename)
        .send()
        .with_context(|| format!("Failed to download {filename} from {CLAP_REPO_OWNER}/{CLAP_REPO_NAME}"))
}

/// Build an ONNX Runtime session for a model file.
fn build_session(path: &PathBuf) -> Result<Session> {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);
    Session::builder()
        .context("Failed to create ONNX session builder")?
        .with_intra_threads(threads)
        .map_err(|e| anyhow::anyhow!("Failed to configure ONNX thread pool: {e}"))?
        .commit_from_file(path)
        .with_context(|| format!("Failed to load ONNX model: {}", path.display()))
}

/// Pick an output by preferred name, falling back to the first output.
fn resolve_output(session: &Session, preferred: &str) -> Result<String> {
    let outputs = session.outputs();
    if outputs.is_empty() {
        bail!("ONNX model exposes no outputs");
    }
    let name = outputs
        .iter()
        .find(|o| o.name() == preferred)
        .or_else(|| outputs.first())
        .map(|o| o.name().to_string())
        .unwrap();
    Ok(name)
}

/// True if the model declares an input with the given name.
fn has_input(session: &Session, name: &str) -> bool {
    session.inputs().iter().any(|i| i.name() == name)
}

/// Log a model's declared inputs/outputs when `CURRIA_DEBUG` is set.
fn debug_io(label: &str, session: &Session) {
    if std::env::var_os("CURRIA_DEBUG").is_none() {
        return;
    }
    let inputs: Vec<&str> = session.inputs().iter().map(|i| i.name()).collect();
    let outputs: Vec<&str> = session.outputs().iter().map(|o| o.name()).collect();
    eprintln!("{label} model inputs: {inputs:?}, outputs: {outputs:?}");
}

/// CLAP audio encoder: log-mel spectrogram → HTSAT → 512-d projection.
pub struct ClapAudioEncoder {
    session: RefCell<Session>,
    mel: MelExtractor,
    output_name: String,
    wants_is_longer: bool,
}

impl ClapAudioEncoder {
    /// Load the audio branch (downloads ~118 MB on first use).
    pub fn new(_device: &Device) -> Result<Self> {
        let path = download(AUDIO_MODEL_FILE)?;
        let session = build_session(&path)?;
        debug_io("CLAP audio", &session);
        let output_name = resolve_output(&session, "audio_embeds")?;
        let wants_is_longer = has_input(&session, "is_longer");

        Ok(Self {
            session: RefCell::new(session),
            mel: MelExtractor::new(),
            output_name,
            wants_is_longer,
        })
    }

    /// Embed a single 10 s audio chunk (48 kHz mono f32 samples).
    pub fn encode_audio_chunk(&self, samples: &[f32]) -> Result<Vec<f32>> {
        let mut embeddings = self.encode_batch(std::slice::from_ref(&samples.to_vec()))?;
        Ok(embeddings.pop().unwrap_or_default())
    }

    /// Embed several chunks and return their L2-normalized mean embedding.
    pub fn encode_chunks(&self, chunks: &[Vec<f32>]) -> Result<Vec<f32>> {
        if chunks.is_empty() {
            bail!("No audio chunks to encode");
        }

        let embeddings = self.encode_batch(chunks)?;

        let mut mean = vec![0.0f32; EMBEDDING_DIM];
        for emb in &embeddings {
            for (m, e) in mean.iter_mut().zip(emb.iter()) {
                *m += e;
            }
        }
        let n = embeddings.len() as f32;
        for m in &mut mean {
            *m /= n;
        }

        Ok(l2_normalize(mean))
    }

    /// Run the audio branch over a batch of chunks, one embedding per chunk.
    fn encode_batch(&self, chunks: &[Vec<f32>]) -> Result<Vec<Vec<f32>>> {
        let batch = chunks.len();
        let mut features: Vec<f32> = Vec::new();
        let mut frames = 0usize;

        for chunk in chunks {
            let waveform = fit_waveform(chunk, CHUNK_SAMPLES);
            let (mel, chunk_frames) = self.mel.log_mel(&waveform);
            if frames == 0 {
                frames = chunk_frames;
            } else if chunk_frames != frames {
                bail!("Inconsistent mel frame counts within a batch");
            }
            features.extend_from_slice(&mel);
        }

        // CLAP expects [batch, 1, frames, n_mels].
        let shape = vec![batch as i64, 1, frames as i64, N_MELS as i64];
        let mut feeds = ort::inputs! {
            "input_features" => Tensor::from_array((shape, features))?
        };
        if self.wants_is_longer {
            let is_longer = Tensor::from_array((vec![batch as i64, 1], vec![false; batch]))?;
            feeds.push(("is_longer".into(), is_longer.into()));
        }

        let mut session = self.session.borrow_mut();
        let outputs = session.run(feeds).context("CLAP audio inference failed")?;
        let (shape, data) = outputs[self.output_name.as_str()]
            .try_extract_tensor::<f32>()
            .context("Failed to read CLAP audio embeddings")?;

        let dim = *shape.last().context("Empty audio embedding shape")? as usize;
        if dim != EMBEDDING_DIM {
            bail!("Unexpected CLAP audio embedding dimension: {dim}");
        }

        Ok(data
            .chunks(EMBEDDING_DIM)
            .take(batch)
            .map(|c| l2_normalize(c.to_vec()))
            .collect())
    }
}

/// CLAP text encoder: RoBERTa tower → 512-d projection.
pub struct ClapTextEncoder {
    session: RefCell<Session>,
    tokenizer: tokenizers::Tokenizer,
    output_name: String,
    wants_attention_mask: bool,
    wants_token_type_ids: bool,
}

impl ClapTextEncoder {
    /// Load the text branch (downloads ~500 MB on first use).
    pub fn new(_device: &Device) -> Result<Self> {
        let path = download(TEXT_MODEL_FILE)?;
        let tokenizer_path = download(TOKENIZER_FILE)?;
        let tokenizer = tokenizers::Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| anyhow::anyhow!("Failed to load CLAP tokenizer: {e}"))?;
        let session = build_session(&path)?;
        debug_io("CLAP text", &session);
        if !has_input(&session, "input_ids") {
            bail!("CLAP text model does not expose an `input_ids` input");
        }
        let output_name = resolve_output(&session, "text_embeds")?;
        let wants_attention_mask = has_input(&session, "attention_mask");
        let wants_token_type_ids = has_input(&session, "token_type_ids");

        Ok(Self {
            session: RefCell::new(session),
            tokenizer,
            output_name,
            wants_attention_mask,
            wants_token_type_ids,
        })
    }

    /// Embed a natural-language query into the shared 512-d CLAP space.
    pub fn encode_text(&self, query: &str) -> Result<Vec<f32>> {
        let encoding = self
            .tokenizer
            .encode(query, true)
            .map_err(|e| anyhow::anyhow!("Failed to tokenize query: {e}"))?;

        let ids: Vec<i64> = encoding.get_ids().iter().map(|&i| i as i64).collect();
        let mask: Vec<i64> = encoding
            .get_attention_mask()
            .iter()
            .map(|&m| m as i64)
            .collect();
        let len = ids.len() as i64;

        let mut feeds = ort::inputs! {
            "input_ids" => Tensor::from_array((vec![1, len], ids))?,
        };
        if self.wants_attention_mask {
            feeds.push((
                "attention_mask".into(),
                Tensor::from_array((vec![1, len], mask))?.into(),
            ));
        }
        if self.wants_token_type_ids {
            let zeros = vec![0i64; len as usize];
            feeds.push((
                "token_type_ids".into(),
                Tensor::from_array((vec![1, len], zeros))?.into(),
            ));
        }

        let mut session = self.session.borrow_mut();
        let outputs = session.run(feeds).context("CLAP text inference failed")?;
        let (shape, data) = outputs[self.output_name.as_str()]
            .try_extract_tensor::<f32>()
            .context("Failed to read CLAP text embedding")?;

        let dim = *shape.last().context("Empty text embedding shape")? as usize;
        if dim != EMBEDDING_DIM {
            bail!("Unexpected CLAP text embedding dimension: {dim}");
        }

        Ok(l2_normalize(data[..EMBEDDING_DIM].to_vec()))
    }
}

/// Scale a vector to unit L2 norm (no-op for the zero vector).
fn l2_normalize(mut v: Vec<f32>) -> Vec<f32> {
    let norm: f32 = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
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

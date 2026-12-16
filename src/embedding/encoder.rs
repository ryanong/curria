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

use crate::signal::CHUNK_SAMPLES;
use crate::embedding::mel::{MelExtractor, N_FRAMES, N_MELS, fit_waveform};
use rayon::prelude::*;

/// HuggingFace repo holding the ONNX CLAP exports.
const CLAP_REPO_OWNER: &str = "Xenova";
const CLAP_REPO_NAME: &str = "clap-htsat-unfused";

/// Model files within that repo.
const AUDIO_MODEL_FILE: &str = "onnx/audio_model.onnx";
const TEXT_MODEL_FILE: &str = "onnx/text_model.onnx";
const TOKENIZER_FILE: &str = "tokenizer.json";

/// Embedding dimensionality produced by the CLAP projection heads.
pub const EMBEDDING_DIM: usize = 512;


/// Detect the best available compute device for the classifier head (candle).
///
/// This governs only the 512→N linear layer used by `train` and `classify`.
/// The CLAP encoders run on ONNX Runtime (see [`build_session`]), which does
/// not consult this device and currently registers no GPU execution provider —
/// so ingest is CPU-bound regardless of what this returns. [`describe_device`]
/// says so, to avoid implying that a `metal` build accelerates embedding.
pub fn detect_device() -> Result<Device> {
    #[cfg(feature = "metal")]
    {
        if let Ok(device) = Device::new_metal(0) {
            return Ok(device);
        }
    }

    #[cfg(feature = "cuda")]
    {
        if let Ok(device) = Device::new_cuda(0) {
            return Ok(device);
        }
    }

    Ok(Device::Cpu)
}

/// Where the classifier head runs on `device`, and where CLAP encoding runs.
pub fn describe_device(device: &Device) -> &'static str {
    if device.is_metal() {
        "Classifier head: Metal. CLAP encoding stays on CPU (ONNX Runtime)."
    } else if device.is_cuda() {
        "Classifier head: CUDA. CLAP encoding stays on CPU (ONNX Runtime)."
    } else {
        "Classifier head: CPU. CLAP encoding also on CPU (ONNX Runtime)."
    }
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
///
/// CPU by default. The `coreml` feature offers the CLAP encoders to Apple's
/// CoreML execution provider, which **measured slower** on this model and is
/// therefore opt-in rather than the default:
///
/// | configuration | 48 tracks / 373 chunks |
/// |---|---|
/// | CPU | **33.3 s** |
/// | CoreML, variable batch | 43.7 s |
/// | CoreML, static shapes only | 37.2 s |
/// | CoreML, batch 1, warm cache | 39.6 s |
///
/// CoreML takes few enough HTSAT nodes that graph partitioning and the
/// resulting CPU/ANE tensor copies cost more than they save; the compiled-model
/// cache and a pinned batch size (tried, to stop it recompiling per input
/// shape) both narrow the loss without closing it. Keep the feature off unless
/// re-measuring on different hardware or a different CLAP export.
///
/// Note this is the only device knob that affects ingest cost. The candle
/// device from [`detect_device`] drives the classifier head, not these
/// sessions.
fn build_session(path: &PathBuf, notes: &mut Vec<String>) -> Result<Session> {
    #[cfg(feature = "coreml")]
    {
        // A CoreML session can fail at *commit* time, not just registration:
        // the model is handed to CoreML to compile, and an export it cannot
        // plan is a hard error. Try it, then fall back to a plain CPU session.
        match commit_session(path, true, notes) {
            Ok(session) => return Ok(session),
            Err(e) => notes.push(format!(
                "CLAP encoding: falling back to CPU, CoreML could not compile this model.\n  {}",
                first_line(&e)
            )),
        }
    }

    commit_session(path, false, notes)
}

/// First line of an error chain, for a one-line diagnostic.
#[cfg(any(feature = "coreml", target_os = "macos"))]
pub(super) fn first_line(error: &anyhow::Error) -> String {
    error
        .chain()
        .last()
        .map(|c| c.to_string())
        .unwrap_or_else(|| error.to_string())
        .lines()
        .next()
        .unwrap_or_default()
        .to_string()
}

fn commit_session(path: &PathBuf, use_coreml: bool, notes: &mut Vec<String>) -> Result<Session> {
    let builder = Session::builder()
        .context("Failed to create ONNX session builder")?
        .with_intra_threads(onnx_threads())
        .map_err(|e| anyhow::anyhow!("Failed to configure ONNX thread pool: {e}"))?
        .with_intra_op_spinning(allow_spinning())
        .map_err(|e| anyhow::anyhow!("Failed to configure ONNX intra-op spinning: {e}"))?;

    let mut builder = if use_coreml {
        with_coreml(builder, notes)?
    } else {
        builder
    };

    builder
        .commit_from_file(path)
        .with_context(|| format!("Failed to load ONNX model: {}", path.display()))
}

/// Whether ONNX Runtime's intra-op threads may spin-wait between tasks.
///
/// Measured off by default (task 4.2): ORT's idle intra-op threads spin
/// instead of sleeping, which is faster when inference is continuous but burns
/// CPU during the decode phase that precedes every chunk. Under concurrency
/// that is decisive — at `--jobs 2` on a 10-core Apple Silicon machine,
/// spinning measured **2.37 tracks/s against 4.95 with it disabled**, because
/// the spinning sessions heat the SoC into thermal throttling that the
/// compute it is supposedly hiding never pays for. `CURRIA_ALLOW_SPIN` restores
/// ORT's default for re-measurement.
pub(super) fn allow_spinning() -> bool {
    std::env::var_os("CURRIA_ALLOW_SPIN").is_some()
}

/// Register the CoreML execution provider, when compiled and permitted.
///
/// Measured slower than CPU on the CLAP HTSAT export (see [`build_session`]),
/// so this is opt-in and off by default.
#[cfg(feature = "coreml")]
fn with_coreml(
    builder: ort::session::builder::SessionBuilder,
    notes: &mut Vec<String>,
) -> Result<ort::session::builder::SessionBuilder> {
    use ort::ep::coreml::ComputeUnits;

    if std::env::var_os("CURRIA_NO_COREML").is_some() {
        notes.push("CLAP encoding: CPU (CoreML disabled by CURRIA_NO_COREML).".to_string());
        return Ok(builder);
    }

    // Left on the default `NeuralNetwork` model format: `MLProgram` cannot
    // compile this export at all, failing with "Invalid tensor rank 0 inferred
    // from ios18.squeeze". Compiled models are cached so that the compile cost
    // is paid once across runs rather than on every session load.
    let mut provider = ort::ep::CoreML::default().with_compute_units(ComputeUnits::All);
    if let Some(dir) = coreml_cache_dir() {
        provider = provider.with_model_cache_dir(dir.to_string_lossy().as_ref());
    }

    // `fail_silently` is the default: ONNX Runtime keeps unsupported nodes on
    // the CPU provider instead of erroring. If registration itself fails
    // (older macOS, no CoreML), recover the builder and carry on CPU-only —
    // an ingest that is merely slow beats one that refuses to run.
    match builder.with_execution_providers([provider.build().fail_silently()]) {
        Ok(builder) => {
            notes.push("CLAP encoding: CoreML (unsupported ops stay on CPU).".to_string());
            Ok(builder)
        }
        Err(e) => {
            notes.push(format!("CLAP encoding: CPU (CoreML registration failed: {e})."));
            Ok(e.recover())
        }
    }
}

/// Directory for CoreML's compiled-model cache, created on demand.
#[cfg(any(feature = "coreml", target_os = "macos"))]
pub(super) fn coreml_cache_dir() -> Option<PathBuf> {
    let dir = crate::infra::paths::coreml_cache_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

#[cfg(not(feature = "coreml"))]
fn with_coreml(
    builder: ort::session::builder::SessionBuilder,
    _notes: &mut Vec<String>,
) -> Result<ort::session::builder::SessionBuilder> {
    Ok(builder)
}

/// Upper bound on ONNX Runtime's intra-op thread pool.
///
/// Measured, not assumed. Sweeping 4/6/8/10 intra-op threads on a 10-core
/// Apple Silicon machine, all four sessions live in one process and timed
/// round-robin so background load perturbed every candidate equally
/// (`examples/sweep_onnx_threads.rs`, best of 7 rounds after a warm-up round,
/// ms per chunk):
///
/// | chunks/batch | 4 threads | 6 | **8** | 10 |
/// |---|---|---|---|---|
/// | 4 | 25.51 | 24.82 | **24.72** | 25.77 |
/// | 8 | 26.93 | 25.28 | **25.15** | 26.19 |
/// | 16 | 27.55 | 26.69 | **25.90** | 26.97 |
///
/// 8 wins at every batch size, and the ordering 8 < 6 < 10 < 4 reproduced
/// exactly across two independent runs that agreed to within 1%, so the
/// margin — though only 4% — is a real effect rather than noise. Using every
/// core is *worse* than using 8: past that, the HTSAT graph's parallel
/// sections are short enough that synchronisation costs more than the
/// added width returns.
///
/// Capped rather than hardcoded, so a machine with fewer than 8 cores is not
/// oversubscribed.
///
/// This is the pool size **per worker session**: each ingest worker owns its
/// own CLAP sessions (see [`ClapAudioEncoder`]), so at `--jobs 2` the process
/// runs two 8-thread pools side by side. The joint (workers, threads) sweep at
/// task 4.1 measured that `threads = 8` stays best even while another worker's
/// sessions run concurrently — halving it to 4 lost more from reduced
/// single-chunk width than it saved in contention — so the per-worker cap
/// stays 8 and concurrency is bought with workers, not wider pools.
const MAX_ONNX_THREADS: usize = 8;

/// ONNX Runtime intra-op thread count for both CLAP sessions.
///
/// `CURRIA_ONNX_THREADS` overrides it, which is how [`MAX_ONNX_THREADS`] was
/// measured; unset or unparseable falls back to the pinned default.
pub(super) fn onnx_threads() -> usize {
    std::env::var_os("CURRIA_ONNX_THREADS")
        .and_then(|v| v.to_str().and_then(|s| s.trim().parse::<usize>().ok()))
        .filter(|n| *n > 0)
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                .min(MAX_ONNX_THREADS)
        })
}

/// Default number of concurrent ingest workers (`--jobs` when it is omitted).
///
/// Derived from the machine rather than hardcoded, as the spec requires: one
/// worker per [`MAX_ONNX_THREADS`] cores, rounded up. Each worker owns a CLAP
/// session with up to `MAX_ONNX_THREADS` intra-op threads, so this ratio
/// reproduces the measured optimum — 2 workers on the 10-core machine that
/// produced the task 1.3/4.1 tables — while scaling down to 1 on a machine
/// small enough that a second 8-thread session would oversubscribe it. It also
/// never exceeds the core count, so the default stays predictable and bounded
/// regardless of hardware. `--jobs` overrides it, and `--jobs 1` remains the
/// serial fallback.
pub fn default_ingest_jobs() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get().div_ceil(MAX_ONNX_THREADS).max(1))
        .unwrap_or(1)
}

/// Fixed encoder batch size, or `None` to submit every chunk of a track in one
/// variable-width pass (the default).
///
/// A track contributes 4-16 chunks, so the unbatched path presents ONNX Runtime
/// with a different batch dimension for nearly every track. That costs nothing
/// on the CPU provider, and pinning the batch to 1 measured no faster
/// (33.8 s vs 33.3 s over 373 chunks), so there is no reason to pin it by
/// default. `CURRIA_CHUNK_BATCH` exists to re-test this against a shape-
/// sensitive execution provider; `0` or unset means unbatched.
fn batch_size() -> Option<usize> {
    std::env::var_os("CURRIA_CHUNK_BATCH")?
        .to_str()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|n| *n > 0)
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

/// Note a model's declared inputs/outputs when `CURRIA_DEBUG` is set.
fn debug_io(label: &str, session: &Session, notes: &mut Vec<String>) {
    if std::env::var_os("CURRIA_DEBUG").is_none() {
        return;
    }
    let inputs: Vec<&str> = session.inputs().iter().map(|i| i.name()).collect();
    let outputs: Vec<&str> = session.outputs().iter().map(|o| o.name()).collect();
    notes.push(format!("{label} model inputs: {inputs:?}, outputs: {outputs:?}"));
}

/// CLAP audio encoder: log-mel spectrogram → HTSAT → 512-d projection.
pub struct ClapAudioEncoder {
    /// Owned, never shared: ONNX Runtime's `run_*` methods take `&mut self`
    /// not because they mutate state but because ORT internals — certain EP
    /// allocators and statistics trackers — are not thread-safe. `ort`
    /// documents this at `session/mod.rs:116-122` and recommends one session
    /// per thread for concurrent inference. Keeping the session a plain owned
    /// field (not `RefCell`, not `Arc<Mutex>`) lets the type system forbid two
    /// threads entering the same session at once: an encoder can only be used
    /// through `&mut self`, which requires exclusive ownership. Do not share
    /// one encoder across threads — create one per worker instead.
    session: Session,
    mel: MelExtractor,
    output_name: String,
    wants_is_longer: bool,
    /// How the session was set up (execution provider, fallbacks), for the
    /// caller to report.
    notes: Vec<String>,
}

impl ClapAudioEncoder {
    /// Load the audio branch (downloads ~118 MB on first use).
    pub fn new(_device: &Device) -> Result<Self> {
        let path = download(AUDIO_MODEL_FILE)?;
        let mut notes = Vec::new();
        let session = build_session(&path, &mut notes)?;
        debug_io("CLAP audio", &session, &mut notes);
        let output_name = resolve_output(&session, "audio_embeds")?;
        let wants_is_longer = has_input(&session, "is_longer");

        Ok(Self {
            session,
            mel: MelExtractor::new(),
            output_name,
            wants_is_longer,
            notes,
        })
    }

    /// How the session was set up, for the caller to report.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Embed several chunks and return one L2-normalized embedding per chunk.
    ///
    /// This is the only encoding entry point: the track-level mean is derived
    /// from these per-chunk vectors by the caller, never computed here, so the
    /// chunk embeddings that `--match-section` needs are always retained.
    ///
    /// Generic over the chunk container so callers may pass whatever they
    /// already hold — `Vec<f32>`, `&[f32]`, or a slice into a larger decode.
    /// A chunk is 480,000 samples (1.9 MB), so requiring owned `Vec`s forced
    /// every caller to clone the whole batch just to call this.
    pub fn encode_chunks_individually<C: AsRef<[f32]> + Sync>(
        &mut self,
        chunks: &[C],
    ) -> Result<Vec<Vec<f32>>> {
        if chunks.is_empty() {
            bail!("No audio chunks to encode");
        }
        self.encode_in_batches(chunks)
    }

    /// Encode in fixed-size groups when a batch size is pinned, otherwise in
    /// one variable-width pass. See [`batch_size`].
    fn encode_in_batches<C: AsRef<[f32]> + Sync>(
        &mut self,
        chunks: &[C],
    ) -> Result<Vec<Vec<f32>>> {
        match batch_size() {
            Some(n) => {
                let mut out = Vec::with_capacity(chunks.len());
                for group in chunks.chunks(n) {
                    out.extend(self.encode_batch(group)?);
                }
                Ok(out)
            }
            None => self.encode_batch(chunks),
        }
    }

    /// Run the audio branch over a batch of chunks, one embedding per chunk.
    ///
    /// The mel stage runs in parallel (see [`mel_batch`]); inference stays
    /// serial, so the returned embeddings are in chunk order.
    fn encode_batch<C: AsRef<[f32]> + Sync>(&mut self, chunks: &[C]) -> Result<Vec<Vec<f32>>> {
        let batch = chunks.len();
        let mels = mel_batch(&self.mel, chunks);

        let mut features: Vec<f32> = Vec::with_capacity(batch * N_FRAMES * N_MELS);
        let mut frames = 0usize;
        for (mel, chunk_frames) in &mels {
            if frames == 0 {
                frames = *chunk_frames;
            } else if *chunk_frames != frames {
                bail!("Inconsistent mel frame counts within a batch");
            }
            features.extend_from_slice(mel);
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

        let outputs = self
            .session
            .run(feeds)
            .context("CLAP audio inference failed")?;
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

/// Log-mel spectrograms for a batch of chunks, in chunk order.
///
/// Chunks are independent and [`MelExtractor`] is immutable and `Sync`, so
/// this is the one part of encoding that parallelises cleanly. The ONNX
/// session cannot: it has its own intra-op thread pool, and each worker owns
/// its session exclusively rather than sharing it.
///
/// `map_init` gives each rayon worker one [`MelScratch`], reused across every
/// chunk that worker handles, rather than one per chunk — the padded buffer
/// alone is ~1.9 MB. Collecting into a `Vec` restores input order, so row `i`
/// is chunk `i`; `mel_batch_matches_serial` tests that rather than trusting
/// it, because a mis-ordered batch would silently attach each embedding to
/// the wrong offset.
///
/// Under concurrency this runs on rayon's **global** pool (D7): N workers each
/// invoke it, and their mel phases simply share the fixed-size pool — rayon
/// bounds the parallelism itself, so there is no oversubscription to manage,
/// only a little work-stealing between phases. `CURRIA_SERIAL_MEL` turns the
/// parallel path off so the two can be measured against each other; it exists
/// for that measurement, not as a user-facing knob.
///
/// Public so `examples/profile_ingest.rs` can time the mel phase the way
/// ingest actually runs it, rather than timing a serial loop that no longer
/// corresponds to anything.
pub fn mel_batch<C: AsRef<[f32]> + Sync>(
    extractor: &MelExtractor,
    chunks: &[C],
) -> Vec<(Vec<f32>, usize)> {
    if std::env::var_os("CURRIA_SERIAL_MEL").is_some() {
        let mut scratch = MelExtractor::scratch();
        return chunks
            .iter()
            .map(|chunk| {
                let waveform = fit_waveform(chunk.as_ref(), CHUNK_SAMPLES);
                extractor.log_mel_into(&mut scratch, &waveform)
            })
            .collect();
    }

    chunks
        .par_iter()
        .map_init(MelExtractor::scratch, |scratch, chunk| {
            let waveform = fit_waveform(chunk.as_ref(), CHUNK_SAMPLES);
            extractor.log_mel_into(scratch, &waveform)
        })
        .collect()
}

/// CLAP text encoder: RoBERTa tower → 512-d projection.
pub struct ClapTextEncoder {
    session: RefCell<Session>,
    tokenizer: tokenizers::Tokenizer,
    output_name: String,
    wants_attention_mask: bool,
    wants_token_type_ids: bool,
    /// How the session was set up, for the caller to report.
    notes: Vec<String>,
}

impl ClapTextEncoder {
    /// Load the text branch (downloads ~500 MB on first use).
    pub fn new(_device: &Device) -> Result<Self> {
        let path = download(TEXT_MODEL_FILE)?;
        let tokenizer_path = download(TOKENIZER_FILE)?;
        let tokenizer = tokenizers::Tokenizer::from_file(&tokenizer_path)
            .map_err(|e| anyhow::anyhow!("Failed to load CLAP tokenizer: {e}"))?;
        let mut notes = Vec::new();
        let session = build_session(&path, &mut notes)?;
        debug_io("CLAP text", &session, &mut notes);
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
            notes,
        })
    }

    /// How the session was set up, for the caller to report.
    pub fn notes(&self) -> &[String] {
        &self.notes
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

/// L2-normalized mean of a set of chunk embeddings.
///
/// This is the derived track-level vector: the classifier and mean-pool search
/// read it exactly as they read the old single stored vector.
pub fn mean_embedding(embeddings: &[Vec<f32>]) -> Vec<f32> {
    if embeddings.is_empty() {
        return Vec::new();
    }
    l2_normalize(centroid(embeddings))
}

/// Arithmetic mean of a set of equal-length vectors, left unnormalized.
/// Empty for an empty set.
pub fn centroid(embeddings: &[Vec<f32>]) -> Vec<f32> {
    let Some(first) = embeddings.first() else {
        return Vec::new();
    };
    let mut mean = vec![0.0f32; first.len()];
    for emb in embeddings {
        for (m, e) in mean.iter_mut().zip(emb.iter()) {
            *m += e;
        }
    }
    let n = embeddings.len() as f32;
    for m in &mut mean {
        *m /= n;
    }
    mean
}

/// Mean pairwise cosine similarity between a track's own chunk embeddings.
///
/// A high score means the track holds one character throughout; a low score
/// means it travels, and that its mean vector is a poor summary of it.
/// Undefined (`None`) for fewer than two chunks.
pub fn homogeneity(embeddings: &[Vec<f32>]) -> Option<f32> {
    if embeddings.len() < 2 {
        return None;
    }

    let mut total = 0.0f32;
    let mut pairs = 0usize;
    for i in 0..embeddings.len() {
        for j in (i + 1)..embeddings.len() {
            total += cosine_similarity(&embeddings[i], &embeddings[j]);
            pairs += 1;
        }
    }

    Some(total / pairs as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homogeneity_is_undefined_below_two_chunks() {
        assert_eq!(homogeneity(&[]), None);
        assert_eq!(homogeneity(&[vec![1.0, 0.0]]), None);
    }

    #[test]
    fn homogeneity_averages_all_pairs() {
        // Three mutually orthogonal chunks: every pair scores 0.
        let chunks = vec![
            vec![1.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0],
            vec![0.0, 0.0, 1.0],
        ];
        assert!(homogeneity(&chunks).unwrap().abs() < 1e-6);

        // Identical chunks score 1.
        let same = vec![vec![0.6, 0.8], vec![0.6, 0.8], vec![0.6, 0.8]];
        assert!((homogeneity(&same).unwrap() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn mean_embedding_is_unit_length() {
        let chunks = vec![vec![1.0, 0.0, 0.0], vec![0.0, 1.0, 0.0]];
        let mean = mean_embedding(&chunks);
        let norm: f32 = mean.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-6);
    }

    /// Parallel mel must agree with serial mel, chunk for chunk and bit for
    /// bit.
    ///
    /// This stands in for "per-chunk embeddings are identical under parallel
    /// and serial execution" without needing the 118 MB ONNX model: inference
    /// is a pure function of the feature tensor, so an identical tensor gives
    /// identical embeddings. The tensor is exactly these rows concatenated.
    ///
    /// Ordering is the real risk. Each chunk here is a different tone, so
    /// every row differs from every other — a permutation would be caught,
    /// which the final distinctness loop insists on rather than assumes.
    #[test]
    fn mel_batch_matches_serial() {
        let extractor = MelExtractor::new();
        let chunks: Vec<Vec<f32>> = (0..8)
            .map(|k| {
                let freq = 220.0 * (k + 1) as f32;
                (0..CHUNK_SAMPLES)
                    .map(|i| {
                        let t = i as f32 / 48_000.0;
                        0.5 * (2.0 * std::f32::consts::PI * freq * t).sin()
                    })
                    .collect()
            })
            .collect();

        let parallel = mel_batch(&extractor, &chunks);
        assert_eq!(parallel.len(), chunks.len());

        for (index, chunk) in chunks.iter().enumerate() {
            let (want, want_frames) = extractor.log_mel(chunk);
            let (got, got_frames) = &parallel[index];
            assert_eq!(*got_frames, want_frames, "frame count differs at chunk {index}");
            assert_eq!(got.len(), want.len(), "mel length differs at chunk {index}");
            let differing = got
                .iter()
                .zip(&want)
                .filter(|(a, b)| a.to_bits() != b.to_bits())
                .count();
            assert_eq!(differing, 0, "chunk {index} differs from serial mel");
        }

        // Without this, the ordering check above would pass vacuously if every
        // chunk happened to produce the same spectrogram.
        for i in 0..parallel.len() {
            for j in (i + 1)..parallel.len() {
                assert_ne!(parallel[i].0, parallel[j].0, "rows {i} and {j} are identical");
            }
        }
    }
}

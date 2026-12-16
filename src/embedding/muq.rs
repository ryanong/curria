//! MuQ, the music-trained encoder behind the tagging embedding.
//!
//! It has no text side and answers "which tracks are similar?" worse than CLAP
//! does, so its vectors are used only to train and apply the classifier.

use anyhow::{Context, Result, bail, ensure};
use ort::session::Session;
use ort::session::builder::SessionBuilder;
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use thiserror::Error;

#[cfg(target_os = "macos")]
use crate::embedding::encoder::{coreml_cache_dir, first_line};
use crate::embedding::encoder::{allow_spinning, mean_embedding, onnx_threads};
use crate::signal::{CHUNK_DURATION_SECS, CHUNK_SAMPLES, TARGET_SAMPLE_RATE, resample};

/// Width of a MuQ embedding.
pub const MUQ_EMBEDDING_DIM: usize = 1024;

/// The sample rate the exported graph takes.
pub const MUQ_SAMPLE_RATE: u32 = 24_000;

/// Samples in one window at [`MUQ_SAMPLE_RATE`].
pub const MUQ_WINDOW_SAMPLES: usize = (CHUNK_DURATION_SECS * MUQ_SAMPLE_RATE as f64) as usize;

/// The log-mel front end. Always runs on the CPU: the power spectrum of
/// ordinary music overflows the 16-bit floats of Apple's Neural Engine.
const LOG_MEL_FILE: &str = "log_mel.onnx";

/// Everything after the front end.
const ENCODER_FILE: &str = "encoder.onnx";

/// The model files are not where curria looks for them.
#[derive(Debug, Error)]
#[error(
    "The MuQ model files are missing from {}\n\
     Create them once with 'uv run scripts/export_muq.py' from the curria repository.",
    path.display()
)]
pub struct MuqModelMissing {
    pub path: PathBuf,
}

/// Fail with [`MuqModelMissing`] unless both model files are in the folder `path`.
pub fn ensure_model_present(path: &Path) -> Result<(), MuqModelMissing> {
    if path.join(LOG_MEL_FILE).is_file() && path.join(ENCODER_FILE).is_file() {
        return Ok(());
    }
    Err(MuqModelMissing {
        path: path.to_path_buf(),
    })
}

/// Where the encoder runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accelerator {
    Cpu,
    /// Apple's Neural Engine, through CoreML. Falls back to the CPU when
    /// unavailable.
    CoreMl,
}

impl Accelerator {
    /// CoreML on macOS, the CPU elsewhere.
    ///
    /// Measured on a 10-core M4 over 40 library tracks (298 windows after the
    /// first track) with `examples/muq_encoder.rs`:
    ///
    /// | encoder runs on | per window |
    /// |---|---|
    /// | CPU, 8 threads | 0.523 s |
    /// | Neural Engine | **0.097 s** |
    ///
    /// The two agree to a cosine similarity of 0.999995. The GPU took 0.321 s,
    /// measured with the front end and encoder still in one graph. CoreML's
    /// newer MLProgram format was no faster and took about 3 minutes to load
    /// every time, even with a model cache.
    ///
    /// Loading takes 12 s the first time, while CoreML compiles the model, and
    /// about 1 s after. The compiled model adds 1.7 GB to
    /// `~/.curria/coreml-cache` once.
    pub fn platform_default() -> Self {
        if cfg!(target_os = "macos") {
            Self::CoreMl
        } else {
            Self::Cpu
        }
    }
}

/// MuQ audio encoder: 48 kHz windows → one 1024-d track vector.
///
/// Owned, never shared, for the reason given on
/// [`ClapAudioEncoder`](crate::embedding::encoder::ClapAudioEncoder): encoding
/// takes `&mut self`, so two threads can only use one encoder through a lock.
pub struct MuqEncoder {
    log_mel: Session,
    encoder: Session,
    notes: Vec<String>,
}

impl MuqEncoder {
    /// Load the model files in the folder `path`, the encoder to run on
    /// `accelerator`.
    pub fn load(path: &Path, accelerator: Accelerator) -> Result<Self> {
        ensure_model_present(path)?;
        let encoder_path = path.join(ENCODER_FILE);
        let mut notes = Vec::new();
        let encoder = match accelerator {
            Accelerator::Cpu => cpu_session(&encoder_path)?,
            Accelerator::CoreMl => coreml_session_or_cpu(&encoder_path, &mut notes)?,
        };
        Ok(Self {
            log_mel: cpu_session(&path.join(LOG_MEL_FILE))?,
            encoder,
            notes,
        })
    }

    /// How the session was set up, for the caller to report.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Embed a track from its 48 kHz windows: the mean of the window
    /// embeddings, at unit length.
    pub fn encode_track<W: AsRef<[f32]>>(&mut self, windows: &[W]) -> Result<Vec<f32>> {
        ensure!(!windows.is_empty(), "No audio windows to encode");
        let embeddings = windows
            .iter()
            .map(|window| self.encode_window(window.as_ref()))
            .collect::<Result<Vec<_>>>()?;
        Ok(mean_embedding(&embeddings))
    }

    /// One window per inference: a fixed input shape is what CoreML runs
    /// fastest.
    fn encode_window(&mut self, window: &[f32]) -> Result<Vec<f32>> {
        let audio = to_muq_rate(window)?;
        let input = Tensor::from_array((vec![1, MUQ_WINDOW_SAMPLES as i64], audio))?;
        let mut spectrogram = self
            .log_mel
            .run(ort::inputs! { "audio" => input })
            .context("The MuQ front end failed")?;
        let log_mel = spectrogram
            .remove("log_mel")
            .context("The MuQ front end returned no spectrogram")?;
        let outputs = self
            .encoder
            .run(ort::inputs! { "log_mel" => log_mel })
            .context("MuQ inference failed")?;
        let (_, embedding) = outputs["embedding"]
            .try_extract_tensor::<f32>()
            .context("Failed to read the MuQ embedding")?;

        if embedding.len() != MUQ_EMBEDDING_DIM {
            bail!("Unexpected MuQ embedding width: {}", embedding.len());
        }
        ensure!(
            embedding.iter().all(|value| value.is_finite()),
            "MuQ produced a non-finite embedding"
        );
        Ok(embedding.to_vec())
    }
}

/// Resample one 48 kHz window to MuQ's input rate.
pub fn to_muq_rate(window: &[f32]) -> Result<Vec<f32>> {
    ensure!(
        window.len() == CHUNK_SAMPLES,
        "A MuQ window must hold {CHUNK_SAMPLES} samples, got {}",
        window.len()
    );
    let mut audio = resample(window, TARGET_SAMPLE_RATE, MUQ_SAMPLE_RATE)?;
    // The resampler's delay is trimmed from the front, leaving the clip that
    // many samples short at the end.
    audio.resize(MUQ_WINDOW_SAMPLES, 0.0);
    Ok(audio)
}

fn session_builder() -> Result<SessionBuilder> {
    Session::builder()
        .context("Failed to create ONNX session builder")?
        .with_intra_threads(onnx_threads())
        .map_err(|e| anyhow::anyhow!("Failed to configure ONNX thread pool: {e}"))?
        .with_intra_op_spinning(allow_spinning())
        .map_err(|e| anyhow::anyhow!("Failed to configure ONNX intra-op spinning: {e}"))
}

fn commit(mut builder: SessionBuilder, path: &Path) -> Result<Session> {
    builder
        .commit_from_file(path)
        .with_context(|| format!("Failed to load the MuQ model: {}", path.display()))
}

fn cpu_session(path: &Path) -> Result<Session> {
    commit(session_builder()?, path)
}

#[cfg(target_os = "macos")]
fn coreml_session_or_cpu(path: &Path, notes: &mut Vec<String>) -> Result<Session> {
    match coreml_session(path) {
        Ok(session) => {
            notes.push("MuQ encoding: CoreML, on the Neural Engine.".to_string());
            Ok(session)
        }
        Err(e) => {
            notes.push(format!(
                "MuQ encoding: falling back to the CPU, which is slower. CoreML could not \
                 load the model.\n  {}",
                first_line(&e)
            ));
            cpu_session(path)
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn coreml_session_or_cpu(path: &Path, notes: &mut Vec<String>) -> Result<Session> {
    notes.push("MuQ encoding: CPU (CoreML exists only on macOS).".to_string());
    cpu_session(path)
}

#[cfg(target_os = "macos")]
fn coreml_session(path: &Path) -> Result<Session> {
    use ort::ep::coreml::{ComputeUnits, ModelFormat};

    let mut provider = ort::ep::CoreML::default()
        .with_model_format(ModelFormat::NeuralNetwork)
        .with_compute_units(ComputeUnits::CPUAndNeuralEngine);
    if let Some(dir) = coreml_cache_dir() {
        provider = provider.with_model_cache_dir(dir.to_string_lossy());
    }
    let builder = session_builder()?
        .with_dimension_override("batch", 1)
        .map_err(|e| anyhow::anyhow!("Failed to fix the MuQ batch size: {e}"))?
        .with_execution_providers([provider.build().error_on_failure()])
        .map_err(|e| anyhow::anyhow!("CoreML registration failed: {e}"))?;
    commit(builder, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_model_error_names_the_path_and_the_script() {
        let path = Path::new("/nowhere/muq.onnx");

        let message = ensure_model_present(path).unwrap_err().to_string();

        assert!(message.contains("/nowhere/muq.onnx"), "{message}");
        assert!(message.contains("scripts/export_muq.py"), "{message}");
    }

    #[test]
    fn a_window_is_resampled_to_exactly_the_length_muq_takes() {
        let audio = to_muq_rate(&vec![0.1; CHUNK_SAMPLES]).unwrap();

        assert_eq!(audio.len(), MUQ_WINDOW_SAMPLES);
    }

    #[test]
    fn a_window_of_the_wrong_length_is_refused() {
        let error = to_muq_rate(&vec![0.1; CHUNK_SAMPLES - 1]).unwrap_err();

        assert!(error.to_string().contains("479999"), "{error}");
    }

    #[test]
    #[ignore = "requires the MuQ model files"]
    fn a_full_scale_tone_embeds_the_same_on_the_accelerator_as_on_the_cpu() {
        let path = crate::infra::paths::muq_model_path().unwrap();
        let tone: Vec<f32> = (0..CHUNK_SAMPLES)
            .map(|i| (i as f32 / 48_000.0 * 220.0 * std::f32::consts::TAU).sin())
            .collect();
        let embed = |accelerator| {
            let mut encoder = MuqEncoder::load(&path, accelerator).unwrap();
            encoder.encode_track(&[&tone]).unwrap()
        };

        let accelerated = embed(Accelerator::platform_default());
        let reference = embed(Accelerator::Cpu);

        let similarity: f32 = accelerated.iter().zip(&reference).map(|(a, b)| a * b).sum();
        assert!(similarity > 0.9999, "cosine similarity {similarity}");
    }

    #[test]
    #[ignore = "requires the MuQ model files"]
    fn a_track_embeds_to_one_unit_length_vector() {
        let path = crate::infra::paths::muq_model_path().unwrap();
        let mut encoder = MuqEncoder::load(&path, Accelerator::platform_default()).unwrap();
        let tone = |frequency: f32| -> Vec<f32> {
            (0..CHUNK_SAMPLES)
                .map(|i| (i as f32 / 48_000.0 * frequency * std::f32::consts::TAU).sin() * 0.5)
                .collect()
        };

        let embedding = encoder.encode_track(&[tone(220.0), tone(440.0)]).unwrap();

        let length = embedding.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert_eq!(embedding.len(), MUQ_EMBEDDING_DIM);
        assert!((length - 1.0).abs() < 1e-5, "length {length}");
    }
}

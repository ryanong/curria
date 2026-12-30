//! The audio half of the listening model, MuQ-MuLan: one pass over a window
//! gives its matching and its tagging embedding.

use anyhow::{Context, Result, ensure};
use ort::session::{Session, SessionOutputs};
use ort::value::Tensor;
use std::path::{Path, PathBuf};
use thiserror::Error;

use crate::embedding::onnx::{cpu_session, neural_engine_session};
use crate::embedding::vectors::l2_normalize;
use crate::embedding::{MATCHING_DIM, TAGGING_DIM};
use crate::signal::CHUNK_SAMPLES;

/// The log-mel front end. Always runs on the CPU: the power spectrum of
/// ordinary music overflows the 16-bit floats of Apple's Neural Engine.
const LOG_MEL_FILE: &str = "log_mel.onnx";

/// Everything after the front end.
const ENCODER_FILE: &str = "encoder.onnx";

/// The listening model's files are not where curria looks for them.
#[derive(Debug, Error)]
#[error("The listening model's files are missing from {}", path.display())]
pub struct ListeningModelMissing {
    pub path: PathBuf,
}

/// Where the encoder runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accelerator {
    Cpu,
    /// Apple's Neural Engine, through CoreML. Falls back to the CPU when
    /// unavailable.
    NeuralEngine,
}

impl Accelerator {
    /// The Neural Engine on macOS, the CPU elsewhere.
    ///
    /// Measured on a 10-core M4 over 155 windows of 20 songs with
    /// `examples/listening_speed.rs`: 0.13 s a window on the Neural Engine and
    /// 0.66 s on the CPU, agreeing to a cosine similarity of 0.99998. The first
    /// load takes 13 s, while CoreML compiles the model, and later ones 2 s.
    /// The compiled model adds 2.4 GB to `~/.curria/coreml-cache` once.
    pub fn platform_default() -> Self {
        if cfg!(target_os = "macos") {
            Self::NeuralEngine
        } else {
            Self::Cpu
        }
    }
}

/// What one pass over a window gives.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowEmbedding {
    /// Comparable with text. Unit length.
    pub matching: Vec<f32>,
    /// Read only by the classifier. Not scaled.
    pub tagging: Vec<f32>,
}

/// Owned, never shared: ONNX Runtime's inference is not thread-safe, so
/// encoding takes `&mut self`, and two threads can only use one encoder
/// through a lock.
pub struct AudioEncoder {
    log_mel: Session,
    encoder: Session,
    notes: Vec<String>,
}

impl AudioEncoder {
    /// Load the model files in the folder `path`, the encoder to run on
    /// `accelerator`.
    pub fn load(path: &Path, accelerator: Accelerator) -> Result<Self> {
        ensure_present(path)?;
        let encoder_path = path.join(ENCODER_FILE);
        let mut notes = Vec::new();
        let encoder = match accelerator {
            Accelerator::Cpu => cpu_session(&encoder_path)?,
            Accelerator::NeuralEngine => neural_engine_or_cpu(&encoder_path, &mut notes)?,
        };
        Ok(Self {
            log_mel: cpu_session(&path.join(LOG_MEL_FILE))?,
            encoder,
            notes,
        })
    }

    /// How the encoder was set up, for the caller to report.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Embed 24 kHz windows, in their order.
    pub fn encode_windows<W: AsRef<[f32]>>(
        &mut self,
        windows: &[W],
    ) -> Result<Vec<WindowEmbedding>> {
        windows
            .iter()
            .map(|window| self.encode_window(window.as_ref()))
            .collect()
    }

    /// One window per inference: a fixed input shape is what CoreML runs
    /// fastest.
    fn encode_window(&mut self, window: &[f32]) -> Result<WindowEmbedding> {
        ensure!(
            window.len() == CHUNK_SAMPLES,
            "A window must hold {CHUNK_SAMPLES} samples, got {}",
            window.len()
        );
        let audio = Tensor::from_array((vec![1, CHUNK_SAMPLES as i64], window.to_vec()))?;
        let mut spectrogram = self
            .log_mel
            .run(ort::inputs! { "audio" => audio })
            .context("The listening model's front end failed")?;
        let log_mel = spectrogram
            .remove("log_mel")
            .context("The listening model's front end returned no spectrogram")?;
        let outputs = self
            .encoder
            .run(ort::inputs! { "log_mel" => log_mel })
            .context("The listening model failed")?;
        Ok(WindowEmbedding {
            matching: l2_normalize(read_vector(&outputs, "matching", MATCHING_DIM)?),
            tagging: read_vector(&outputs, "tagging", TAGGING_DIM)?,
        })
    }
}

/// The output `name`, which must be `width` finite numbers.
pub(super) fn read_vector(outputs: &SessionOutputs, name: &str, width: usize) -> Result<Vec<f32>> {
    let (_, vector) = outputs[name]
        .try_extract_tensor::<f32>()
        .with_context(|| format!("Failed to read the {name} embedding"))?;
    ensure!(
        vector.len() == width,
        "Unexpected width of the {name} embedding: {}",
        vector.len()
    );
    ensure!(
        vector.iter().all(|value| value.is_finite()),
        "The {name} embedding is not finite"
    );
    Ok(vector.to_vec())
}

fn ensure_present(path: &Path) -> Result<(), ListeningModelMissing> {
    if path.join(LOG_MEL_FILE).is_file() && path.join(ENCODER_FILE).is_file() {
        return Ok(());
    }
    Err(ListeningModelMissing {
        path: path.to_path_buf(),
    })
}

fn neural_engine_or_cpu(path: &Path, notes: &mut Vec<String>) -> Result<Session> {
    match neural_engine_session(path) {
        Ok(session) => {
            notes.push("Listening on the Neural Engine.".to_string());
            Ok(session)
        }
        Err(error) => {
            notes.push(format!(
                "Listening on the CPU, which is slower: {}",
                first_line(&error)
            ));
            cpu_session(path)
        }
    }
}

/// First line of an error's cause, for a one-line note.
fn first_line(error: &anyhow::Error) -> String {
    let cause = error.root_cause().to_string();
    cause.lines().next().unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::model_files;
    use crate::embedding::saved_vectors::SavedVectors;
    use crate::embedding::vectors::cosine_similarity;
    use crate::signal::TARGET_SAMPLE_RATE;

    /// The window `scripts/export_muq_mulan.py` saves PyTorch's vectors of:
    /// three sawtooths.
    fn chord() -> Vec<f32> {
        (0..CHUNK_SAMPLES)
            .map(|i| {
                let rate = TARGET_SAMPLE_RATE as usize;
                let saw = |hertz: usize| 2.0 * ((hertz * i % rate) as f64 / rate as f64) - 1.0;
                (0.2 * (saw(220) + saw(277) + saw(330))) as f32
            })
            .collect()
    }

    fn encode_chord(accelerator: Accelerator) -> WindowEmbedding {
        let path = model_files::audio_model_dir().unwrap();
        let mut encoder = AudioEncoder::load(&path, accelerator).unwrap();
        encoder.encode_windows(&[chord()]).unwrap().remove(0)
    }

    #[test]
    fn a_missing_model_error_names_the_path() {
        let path = Path::new("/nowhere/listening-model");

        let message = ensure_present(path).unwrap_err().to_string();

        assert!(message.contains("/nowhere/listening-model"), "{message}");
    }

    #[test]
    #[ignore = "requires the listening model's files"]
    fn a_window_of_the_wrong_length_is_refused() {
        let path = model_files::audio_model_dir().unwrap();
        let mut encoder = AudioEncoder::load(&path, Accelerator::Cpu).unwrap();

        let error = encoder
            .encode_windows(&[vec![0.1; CHUNK_SAMPLES - 1]])
            .unwrap_err();

        assert!(error.to_string().contains("239999"), "{error}");
    }

    #[test]
    #[ignore = "requires the listening model's files"]
    fn a_window_gives_a_unit_length_matching_and_a_tagging_embedding() {
        let embedding = encode_chord(Accelerator::platform_default());

        let length = embedding.matching.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert_eq!(embedding.matching.len(), MATCHING_DIM);
        assert_eq!(embedding.tagging.len(), TAGGING_DIM);
        assert!((length - 1.0).abs() < 1e-5, "length {length}");
    }

    #[test]
    #[ignore = "requires the listening model's files"]
    fn a_window_embeds_as_in_pytorch_on_the_cpu_and_the_accelerator() {
        let saved = SavedVectors::load();

        for accelerator in [Accelerator::Cpu, Accelerator::platform_default()] {
            let embedding = encode_chord(accelerator);
            let matching = cosine_similarity(&embedding.matching, &saved.matching);
            let tagging = cosine_similarity(&embedding.tagging, &saved.tagging);
            assert!(matching >= 0.9999, "{accelerator:?} matching {matching}");
            assert!(tagging >= 0.9999, "{accelerator:?} tagging {tagging}");
        }
    }
}

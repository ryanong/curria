//! ONNX Runtime sessions, on the CPU or through Apple's CoreML.

use anyhow::{Context, Result, anyhow};
use ort::session::Session;
use ort::session::builder::SessionBuilder;
use std::path::Path;

/// Upper bound on a session's threads. Measured on a 10-core Apple Silicon
/// machine: 8 beat 4, 6 and 10, because past it synchronising costs more than
/// the added width returns.
const MAX_THREADS: usize = 8;

/// A session on the CPU.
pub(super) fn cpu_session(path: &Path) -> Result<Session> {
    commit(session_builder()?, path)
}

/// A session on Apple's Neural Engine, for a model whose `batch` is always 1.
///
/// CoreML keeps its compiled copy of the model, so only the first load is slow.
/// Its newer MLProgram format was no faster for this kind of encoder, and took minutes
/// to load every time.
#[cfg(target_os = "macos")]
pub(super) fn neural_engine_session(path: &Path) -> Result<Session> {
    use ort::ep::coreml::{ComputeUnits, ModelFormat};

    let compiled_models = crate::infra::paths::coreml_cache_dir()?;
    std::fs::create_dir_all(&compiled_models)?;
    let provider = ort::ep::CoreML::default()
        .with_model_format(ModelFormat::NeuralNetwork)
        .with_compute_units(ComputeUnits::CPUAndNeuralEngine)
        .with_model_cache_dir(compiled_models.to_string_lossy());
    let builder = session_builder()?
        .with_dimension_override("batch", 1)
        .map_err(|e| anyhow!("Failed to fix the batch size: {e}"))?
        .with_execution_providers([provider.build().error_on_failure()])
        .map_err(|e| anyhow!("CoreML registration failed: {e}"))?;
    commit(builder, path)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn neural_engine_session(_: &Path) -> Result<Session> {
    anyhow::bail!("CoreML exists only on macOS")
}

/// Idle threads sleep instead of spinning: spinning heats the machine into
/// slowing down while the next song is being decoded.
fn session_builder() -> Result<SessionBuilder> {
    Session::builder()
        .context("Failed to create ONNX session builder")?
        .with_intra_threads(threads())
        .map_err(|e| anyhow!("Failed to configure ONNX thread pool: {e}"))?
        .with_intra_op_spinning(false)
        .map_err(|e| anyhow!("Failed to configure ONNX intra-op spinning: {e}"))
}

fn commit(mut builder: SessionBuilder, path: &Path) -> Result<Session> {
    builder
        .commit_from_file(path)
        .with_context(|| format!("Failed to load the model file {}", path.display()))
}

fn threads() -> usize {
    std::thread::available_parallelism()
        .map_or(4, |cores| cores.get())
        .min(MAX_THREADS)
}

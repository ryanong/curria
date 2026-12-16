//! Where curria keeps its files. Everything lives under `~/.curria` unless a
//! path is given explicitly.

use anyhow::{Context, Result};
use std::path::PathBuf;

const DATA_DIR: &str = ".curria";
const DB_FILE: &str = "library.db";
const CONFIG_FILE: &str = "config.toml";
const COREML_CACHE_DIR: &str = "coreml-cache";
const MODELS_DIR: &str = "models";
const MUQ_MODEL_DIR: &str = "muq-large-l4-8-v1";

/// The database and config file a library is opened from.
#[derive(Debug, Clone)]
pub struct Paths {
    pub db: PathBuf,
    pub config: PathBuf,
}

impl Paths {
    /// Resolve each path, falling back to its default location when absent.
    pub fn resolve(db: Option<PathBuf>, config: Option<PathBuf>) -> Result<Self> {
        Ok(Self {
            db: db.map(Ok).unwrap_or_else(default_db_path)?,
            config: config.map(Ok).unwrap_or_else(default_config_path)?,
        })
    }
}

/// `~/.curria`.
pub fn data_dir() -> Result<PathBuf> {
    let home = std::env::var("HOME").context("HOME environment variable not set")?;
    Ok(PathBuf::from(home).join(DATA_DIR))
}

/// `~/.curria/library.db`.
pub fn default_db_path() -> Result<PathBuf> {
    Ok(data_dir()?.join(DB_FILE))
}

/// `~/.curria/config.toml`, next to the default database.
pub fn default_config_path() -> Result<PathBuf> {
    Ok(data_dir()?.join(CONFIG_FILE))
}

/// `~/.curria/coreml-cache`, where CoreML keeps compiled models between runs.
pub fn coreml_cache_dir() -> Result<PathBuf> {
    Ok(data_dir()?.join(COREML_CACHE_DIR))
}

/// `~/.curria/models`, for model files that are produced rather than
/// downloaded.
pub fn models_dir() -> Result<PathBuf> {
    Ok(data_dir()?.join(MODELS_DIR))
}

/// The folder `scripts/export_muq.py` writes the MuQ model files to.
pub fn muq_model_path() -> Result<PathBuf> {
    Ok(models_dir()?.join(MUQ_MODEL_DIR))
}

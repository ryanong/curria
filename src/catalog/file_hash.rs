//! Telling whether two files are the same, byte for byte.

use anyhow::Result;
use sha2::{Digest, Sha256};
use std::path::Path;

/// Compute SHA256 hash of a file.
pub fn compute_file_hash(path: &Path) -> Result<String> {
    let data = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let result = hasher.finalize();
    Ok(result.iter().map(|b| format!("{:02x}", b)).collect())
}

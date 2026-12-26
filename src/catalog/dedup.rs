use anyhow::Result;
use sha2::{Digest, Sha256};
use std::path::Path;

use crate::catalog::Track;

/// Which song a track is a recording of: its title and artist as
/// deduplication compares them, or the track itself when it carries neither.
/// Copies of one song share a key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SongKey(String);

impl SongKey {
    pub fn of(track: &Track) -> Self {
        let fingerprint = metadata_key(track);
        if fingerprint.is_empty() {
            return Self(format!("track {}", track.id()));
        }
        Self(fingerprint)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for SongKey {
    fn from(key: String) -> Self {
        Self(key)
    }
}

/// Compute SHA256 hash of a file.
pub fn compute_file_hash(path: &Path) -> Result<String> {
    let data = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let result = hasher.finalize();
    Ok(result.iter().map(|b| format!("{:02x}", b)).collect())
}

fn metadata_key(track: &Track) -> String {
    normalize_metadata_key(
        track.tags.artist.as_deref().unwrap_or(""),
        track.tags.title.as_deref().unwrap_or(""),
    )
}

/// Normalize artist + title for comparison: lowercase, strip punctuation.
fn normalize_metadata_key(artist: &str, title: &str) -> String {
    let normalize = |s: &str| -> String {
        s.to_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };

    let a = normalize(artist);
    let t = normalize(title);

    if a.is_empty() && t.is_empty() {
        String::new()
    } else {
        format!("{} - {}", a, t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_share_a_key_whatever_their_case_and_punctuation() {
        assert_eq!(
            normalize_metadata_key("DJ Test", "My Song!"),
            normalize_metadata_key("dj test", "my song"),
        );
    }

    #[test]
    fn different_songs_have_different_keys() {
        assert_ne!(
            normalize_metadata_key("DJ Test", "My Song"),
            normalize_metadata_key("DJ Test", "Other Song"),
        );
    }
}

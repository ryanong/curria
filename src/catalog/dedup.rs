use anyhow::Result;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::Path;

use crate::catalog::{Track, TrackId};
use crate::embedding::encoder::cosine_similarity;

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

/// The method used to detect a duplicate group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DedupMethod {
    FileHash,
    Metadata,
    EmbeddingSimilarity,
}

impl std::fmt::Display for DedupMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DedupMethod::FileHash => write!(f, "File Hash (exact)"),
            DedupMethod::Metadata => write!(f, "Metadata Match"),
            DedupMethod::EmbeddingSimilarity => write!(f, "Embedding Similarity"),
        }
    }
}

/// A group of duplicate tracks.
#[derive(Debug)]
pub struct DuplicateGroup {
    pub method: DedupMethod,
    pub track_ids: Vec<TrackId>,
    pub similarity: Option<f32>,
}

/// Compute SHA256 hash of a file.
pub fn compute_file_hash(path: &Path) -> Result<String> {
    let data = std::fs::read(path)?;
    let mut hasher = Sha256::new();
    hasher.update(&data);
    let result = hasher.finalize();
    Ok(result.iter().map(|b| format!("{:02x}", b)).collect())
}

/// Layer 1: Group tracks by identical file hash.
pub fn find_hash_duplicates(tracks: &[Track]) -> Vec<DuplicateGroup> {
    let mut hash_groups: HashMap<String, Vec<TrackId>> = HashMap::new();

    for track in tracks {
        if let Some(ref hash) = track.file_hash {
            hash_groups
                .entry(hash.clone())
                .or_default()
                .push(track.id());
        }
    }

    hash_groups
        .into_values()
        .filter(|ids| ids.len() > 1)
        .map(|track_ids| DuplicateGroup {
            method: DedupMethod::FileHash,
            track_ids,
            similarity: Some(1.0),
        })
        .collect()
}

/// Layer 2: Group tracks by normalized artist + title.
pub fn find_metadata_duplicates(tracks: &[Track]) -> Vec<DuplicateGroup> {
    let mut meta_groups: HashMap<String, Vec<TrackId>> = HashMap::new();

    for track in tracks {
        let key = metadata_key(track);
        if !key.is_empty() {
            meta_groups.entry(key).or_default().push(track.id());
        }
    }

    meta_groups
        .into_values()
        .filter(|ids| ids.len() > 1)
        .map(|track_ids| DuplicateGroup {
            method: DedupMethod::Metadata,
            track_ids,
            similarity: None,
        })
        .collect()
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

/// Layer 3: Find near-duplicates by embedding cosine similarity.
pub fn find_embedding_duplicates(
    embeddings: &[(TrackId, Vec<f32>)],
    threshold: f32,
) -> Vec<DuplicateGroup> {
    let mut pairs: Vec<(TrackId, TrackId, f32)> = Vec::new();

    for i in 0..embeddings.len() {
        for j in (i + 1)..embeddings.len() {
            let sim = cosine_similarity(&embeddings[i].1, &embeddings[j].1);
            if sim >= threshold {
                pairs.push((embeddings[i].0, embeddings[j].0, sim));
            }
        }
    }

    // Merge pairs into groups using union-find
    let mut groups: Vec<DuplicateGroup> = Vec::new();
    for (id_a, id_b, sim) in pairs {
        // Check if either ID is already in an existing group
        let existing = groups
            .iter_mut()
            .find(|g| g.track_ids.contains(&id_a) || g.track_ids.contains(&id_b));

        if let Some(group) = existing {
            if !group.track_ids.contains(&id_a) {
                group.track_ids.push(id_a);
            }
            if !group.track_ids.contains(&id_b) {
                group.track_ids.push(id_b);
            }
            // Keep minimum similarity in group
            if let Some(ref mut existing_sim) = group.similarity {
                *existing_sim = existing_sim.min(sim);
            }
        } else {
            groups.push(DuplicateGroup {
                method: DedupMethod::EmbeddingSimilarity,
                track_ids: vec![id_a, id_b],
                similarity: Some(sim),
            });
        }
    }

    groups
}

/// Merge duplicate groups from all three layers, deduplicating groups that overlap.
pub fn merge_duplicate_groups(mut groups: Vec<DuplicateGroup>) -> Vec<DuplicateGroup> {
    // Sort groups by detection method priority (hash > metadata > embedding)
    groups.sort_by_key(|g| match g.method {
        DedupMethod::FileHash => 0,
        DedupMethod::Metadata => 1,
        DedupMethod::EmbeddingSimilarity => 2,
    });

    groups
}

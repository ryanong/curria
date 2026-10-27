//! Where a training run's labels come from: a CSV or a folder per label,
//! which seed the catalog, or the positive fits already stored.

use anyhow::{Context, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::catalog::CatalogRepository;

/// A source of label assignments.
#[derive(Debug, Clone)]
pub enum TrainingLabels {
    /// `path,label[,label…]` rows after a header line.
    Csv(PathBuf),
    /// One subdirectory per label, holding that label's audio files.
    Folders(PathBuf),
    /// The labels the catalog already holds with a positive fit.
    Stored,
}

/// Track path → the labels assigned to it.
pub type LabelAssignments = HashMap<String, Vec<String>>;

impl TrainingLabels {
    pub fn load(&self, catalog: &CatalogRepository) -> Result<LabelAssignments> {
        match self {
            Self::Csv(path) => load_labels_from_csv(path),
            Self::Folders(dir) => discover_labels_from_folders(dir),
            Self::Stored => load_labels_from_catalog(catalog),
        }
    }
}

fn load_labels_from_csv(path: &Path) -> Result<LabelAssignments> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read labels CSV: {}", path.display()))?;

    let mut assignments = LabelAssignments::new();

    for line in content.lines().skip(1) {
        // Skip header
        let parts = split_csv_line(line);
        if parts.len() >= 2 {
            let track_path = parts[0].clone();
            let labels: Vec<String> = parts[1..]
                .iter()
                .filter(|s| !s.is_empty())
                .cloned()
                .collect();
            if !track_path.is_empty() && !labels.is_empty() {
                assignments.insert(track_path, labels);
            }
        }
    }

    Ok(assignments)
}

/// Split a CSV line on commas, honouring double-quoted fields so that file
/// paths containing commas survive intact.
fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' if in_quotes && chars.peek() == Some(&'"') => {
                // Escaped quote inside a quoted field.
                current.push('"');
                chars.next();
            }
            '"' => in_quotes = !in_quotes,
            ',' if !in_quotes => {
                fields.push(current.trim().to_string());
                current.clear();
            }
            _ => current.push(c),
        }
    }
    fields.push(current.trim().to_string());

    fields
}

fn discover_labels_from_folders(dir: &Path) -> Result<LabelAssignments> {
    let mut assignments = LabelAssignments::new();

    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read label directory: {}", dir.display()))?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            let label = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_string();

            if label.is_empty() || label.starts_with('.') {
                continue;
            }

            // Recursively find audio files in this label folder
            for track_path in find_audio_files(&path)? {
                assignments
                    .entry(track_path)
                    .or_default()
                    .push(label.clone());
            }
        }
    }

    Ok(assignments)
}

fn find_audio_files(dir: &Path) -> Result<Vec<String>> {
    let mut files = Vec::new();
    let extensions = ["mp3", "wav", "aiff", "aif", "flac", "m4a"];

    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            files.extend(find_audio_files(&path)?);
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            if extensions.contains(&ext.to_lowercase().as_str()) {
                files.push(path.to_string_lossy().to_string());
            }
        }
    }

    Ok(files)
}

fn load_labels_from_catalog(catalog: &CatalogRepository) -> Result<LabelAssignments> {
    Ok(catalog
        .training_set(None)?
        .into_iter()
        .filter(|(_, examples)| !examples.positives.is_empty())
        .map(|(source, examples)| (source.path, examples.positives))
        .collect())
}

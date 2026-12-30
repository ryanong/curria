//! Made-up libraries, tracks and models that several test files use.

// Each test binary uses its own part of this.
#![allow(dead_code)]

#[cfg(feature = "playlist-files")]
pub mod home;

use curria::catalog::{Fit, Provenance, TrackId};
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::features::{AudioFeatures, TempoCandidate};
use curria::{Library, embedding};

/// A private in-memory library for one test.
pub fn test_library() -> Library {
    Library::in_memory().expect("Failed to open in-memory library")
}

/// Store a track-level mean embedding, with no chunk rows, at `version`.
pub fn store_mean_embedding_at(library: &Library, track_id: TrackId, mean: &[f32], version: i64) {
    let embedding = TrackEmbedding {
        chunks: Vec::new(),
        mean: mean.to_vec(),
        mean_tagging: vec![0.1; embedding::TAGGING_DIM],
        homogeneity: None,
    };
    library
        .embeddings()
        .write(track_id, &embedding, version)
        .unwrap();
}

/// Store a track-level mean embedding at the current analyzer version.
pub fn store_mean_embedding(library: &Library, track_id: TrackId, mean: &[f32]) {
    store_mean_embedding_at(library, track_id, mean, embedding::VERSION);
}

/// Store per-chunk embeddings plus the derived track-level mean.
pub fn store_chunks(library: &Library, track_id: TrackId, chunks: &[(f64, Vec<f32>)]) {
    let rows: Vec<ChunkEmbedding> = chunks
        .iter()
        .enumerate()
        .map(|(i, (offset, embedding))| ChunkEmbedding {
            chunk_index: i,
            offset_secs: *offset,
            embedding: embedding.clone(),
            tagging: vec![0.1; embedding::TAGGING_DIM],
        })
        .collect();
    library
        .embeddings()
        .write(
            track_id,
            &TrackEmbedding::from_chunks(rows),
            embedding::VERSION,
        )
        .unwrap();
}

/// A minimal computed record: a pulsed track at `bpm`, with everything else
/// at its "undefined" sentinel.
pub fn features_at(bpm: f32) -> AudioFeatures {
    AudioFeatures {
        analyzed_secs: 300.0,
        tempo_candidates: vec![TempoCandidate {
            bpm,
            strength: 1.0,
            octave_of_primary: Some(1),
        }],
        beat_confidence: 0.9,
        tempo_stability: Some(0.8),
        onset_rate: 2.0,
        hpss_ratio: 0.5,
        attack_sharpness: 0.0,
        decay_time: None,
        lufs: -20.0,
        crest_factor: 10.0,
        dynamic_range: 5.0,
        key_sequence: Vec::new(),
        key_confidence: 0.0,
        mode: None,
        modulation_count: 0,
        spectral_centroid: 1000.0,
        spectral_rolloff: 3000.0,
        spectral_flatness: 0.1,
        spectral_bandwidth: 1500.0,
        stereo_width: 0.0,
        low_end_energy: 0.2,
        timbre_jitter: 0.05,
    }
}

pub fn sample_metadata(path: &str) -> curria::catalog::TrackMetadata {
    curria::catalog::TrackMetadata {
        path: path.to_string(),
        title: Some(format!("Track {}", path)),
        artist: Some("Test Artist".to_string()),
        album: Some("Test Album".to_string()),
        genre: Some("Electronic".to_string()),
        bpm: Some(128.0),
        key: Some("Am".to_string()),
        rating: Some(5),
        custom_tags: None,
        duration_secs: Some(240.0),
        color_label: None,
        play_count: Some(10),
        ..Default::default()
    }
}

pub fn fit(value: u8) -> Fit {
    Fit::new(value).unwrap()
}

/// A track's label rows as sorted `(label, provenance, fit)` triples.
pub fn labels_of(library: &Library, track_id: TrackId) -> Vec<(String, Provenance, Option<u8>)> {
    library
        .labels()
        .labels_for(track_id)
        .unwrap()
        .into_iter()
        .map(|l| (l.name, l.provenance, l.fit.map(Fit::value)))
        .collect()
}

pub fn row(
    label: &str,
    provenance: Provenance,
    fit: Option<u8>,
) -> (String, Provenance, Option<u8>) {
    (label.to_string(), provenance, fit)
}

/// A unique on-disk path for tests that need a real file (in-memory databases
/// cannot be reopened).
pub fn temp_db_path(name: &str) -> std::path::PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("curria-test-{name}-{unique}.db"))
}

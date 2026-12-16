//! Tracks for the state tests, built without a library.

use std::collections::HashMap;

use curria::ListedTrack;
use curria::catalog::{AudioSource, Label, Provenance, Track, TrackId, TrackTags};

/// Track `id`, carrying `labels` with no fit.
pub fn listed(id: i64, labels: &[&str]) -> ListedTrack {
    ListedTrack {
        track: Track {
            source: AudioSource {
                id: TrackId(id),
                path: format!("/music/{id}.mp3"),
                duration_secs: None,
            },
            tags: TrackTags::default(),
            file_hash: None,
        },
        labels: labels
            .iter()
            .map(|name| Label {
                name: name.to_string(),
                provenance: Provenance::Assigned,
                fit: None,
                reviewed: false,
            })
            .collect(),
        scores: HashMap::new(),
    }
}

//! Tracks for the state tests, built without a library.

use std::collections::HashMap;

use crate::state::TrackList;
use curria::catalog::{AudioSource, Label, Provenance, Track, TrackId, TrackTags};
use curria::song_tempo::ShownBpm;
use curria::{ListedTrack, SearchOutcome, SearchReport};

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
        sound_tags: Vec::new(),
        intensity: None,
        key: None,
        tempo: ShownBpm::Unknown,
        hidden_at: None,
    }
}

/// `track`, with the saved sound tag `term`.
pub fn sounding(mut track: ListedTrack, term: &str) -> ListedTrack {
    track.sound_tags.push(term.to_string());
    track
}

/// `track`, hidden by the user.
pub fn hidden(track: ListedTrack) -> ListedTrack {
    hidden_at(track, "2026-12-29 12:00:00.000")
}

pub fn hidden_at(mut track: ListedTrack, time: &str) -> ListedTrack {
    track.hidden_at = Some(time.to_string());
    track
}

/// `track` by `artist`.
pub fn by(mut track: ListedTrack, artist: &str) -> ListedTrack {
    track.track.tags.artist = Some(artist.to_string());
    track
}

/// `track` from the album `title`.
pub fn on_album(mut track: ListedTrack, title: &str) -> ListedTrack {
    track.track.tags.album = Some(title.to_string());
    track
}

/// `track` with a rated row for `label`.
pub fn with_fit(mut track: ListedTrack, label: &str, fit: u8) -> ListedTrack {
    track.labels.push(Label {
        name: label.to_string(),
        provenance: Provenance::Assigned,
        fit: Some(curria::catalog::Fit::new(fit).unwrap()),
        reviewed: true,
    });
    track
}

/// `track` with an unrated suggestion of `label`.
pub fn with_suggestion(mut track: ListedTrack, label: &str) -> ListedTrack {
    track.labels.push(Label {
        name: label.to_string(),
        provenance: Provenance::Suggested,
        fit: None,
        reviewed: false,
    });
    track
}

/// `track` with the latest model's score for `label`.
pub fn with_score(
    mut track: ListedTrack,
    label: &str,
    score: f64,
    provisional: bool,
) -> ListedTrack {
    track.scores.insert(
        label.to_string(),
        curria::modeling::scores::LabelScore {
            model_id: 1,
            score,
            provisional,
        },
    );
    track
}

/// A search report that ranks the tracks `ids`, best first.
pub fn report_ranking(tracks: &TrackList, ids: &[i64]) -> SearchReport {
    let hits = ids
        .iter()
        .map(|&id| curria::SearchHit {
            result: curria::search::SearchResult {
                track: tracks
                    .find(curria::catalog::TrackId(id))
                    .unwrap()
                    .track
                    .clone(),
                score: Some(0.5),
                matched_offset_secs: None,
            },
            computed: None,
            labels: Vec::new(),
            homogeneity: None,
            sound_tags: Vec::new(),
        })
        .collect();
    SearchReport {
        unwanted_tracks: Default::default(),
        notes: Vec::new(),
        unwanted: Vec::new(),
        outcome: SearchOutcome::Ranked(hits),
    }
}

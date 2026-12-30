//! Choose and grade every song's measured tempo, and check how often sure
//! tempos agree with file BPMs.
//!
//! Cheap enough to run whole after every read of the home and every listening
//! pass: it works on stored analysis and embeddings, not on audio.

use anyhow::Result;
use std::collections::HashMap;

use crate::catalog::TrackId;
use crate::embedding::repository::EmbeddingRepository;
use crate::features::audio_features::PULSE_THRESHOLD;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;
use crate::features::tempo::WINDOW_SECS;
use crate::features::{self, AudioFeatures};
use crate::infra::db::Db;
use crate::song_tempo::grade::{Grade, MeasuredTempo, SuggestedTempos};
use crate::song_tempo::intensity_tempo::tempo_suggested_by;
use crate::song_tempo::neighbour_vote::{Voter, neighbour_tempo};
use crate::song_tempo::repository::{TempoCheck, TempoRepository};

/// Version of the octave choice and grading, stored with each result.
pub const TEMPO_VERSION: i64 = 2;

/// A sure tempo agrees with a file BPM within this many BPM. File BPMs are
/// often whole numbers, so this allows rounding and a little error.
const AGREEMENT_BPM: f64 = 1.5;

/// Writing is offered while at least this share of checked songs agree.
const WRITABLE_AGREEMENT: f64 = 0.95;

impl TempoCheck {
    /// Whether sure tempos are reliable enough to write to the home.
    pub fn allows_writing(&self) -> bool {
        self.version == TEMPO_VERSION
            && self.songs > 0
            && self.agreeing as f64 >= WRITABLE_AGREEMENT * self.songs as f64
    }
}

pub struct MeasureTempo<'a> {
    db: &'a Db,
}

impl<'a> MeasureTempo<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self) -> Result<TempoCheck> {
        let conn = self.db.conn();
        let tempos = TempoRepository::new(conn);
        let voters = tempos.voters()?;
        let embeddings: HashMap<_, _> = EmbeddingRepository::new(conn)
            .all_mean_embeddings()?
            .into_iter()
            .collect();

        let analyzed = FeatureRepository::new(conn).all()?;
        let ids: Vec<_> = analyzed.iter().map(|(track_id, ..)| *track_id).collect();
        let intensities = IntensityRepository::new(conn).for_tracks(&ids)?;

        let measured: Vec<_> = analyzed
            .into_iter()
            .filter(|(_, version, features)| says_whether_there_is_a_beat(*version, features))
            .map(|(track_id, _, features)| {
                let suggested = SuggestedTempos {
                    by_neighbours: embeddings
                        .get(&track_id)
                        .and_then(|embedding| neighbour_tempo(track_id, embedding, &voters)),
                    by_intensity: intensities.get(&track_id).map(tempo_suggested_by),
                };
                (
                    track_id,
                    MeasuredTempo::choose((&features).into(), suggested),
                )
            })
            .collect();

        let check = check_against_files(&measured, &voters);
        tempos.replace_all(&measured, TEMPO_VERSION)?;
        tempos.save_check(check)?;
        Ok(check)
    }
}

/// Whether the analysis can tell a song with a beat from one without. It cannot
/// for a song too short to look for one, nor where an older version heard a
/// weak beat and did not keep its tempo.
fn says_whether_there_is_a_beat(version: i64, features: &AudioFeatures) -> bool {
    let beat_was_dropped = version < features::VERSION
        && features.tempo_candidates.is_empty()
        && features.beat_confidence >= PULSE_THRESHOLD;
    features.analyzed_secs >= WINDOW_SECS && !beat_was_dropped
}

/// How often voters' sure tempos match their own file BPMs. Each song was
/// chosen without its own vote, so this is a leave-one-out check. Songs whose
/// tempo the user set are left out: the check is about files.
fn check_against_files(measured: &[(TrackId, MeasuredTempo)], voters: &[Voter]) -> TempoCheck {
    let file_bpms: HashMap<_, _> = voters
        .iter()
        .filter(|voter| !voter.is_chosen)
        .map(|voter| (voter.track_id, voter.bpm))
        .collect();
    let mut check = TempoCheck {
        songs: 0,
        agreeing: 0,
        version: TEMPO_VERSION,
    };
    for (track_id, tempo) in measured {
        let (Some(file_bpm), Grade::Sure, Some(bpm)) =
            (file_bpms.get(track_id), tempo.grade, tempo.bpm)
        else {
            continue;
        };
        check.songs += 1;
        if (bpm - file_bpm).abs() <= AGREEMENT_BPM {
            check.agreeing += 1;
        }
    }
    check
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agreement_below_95_percent_does_not_allow_writing() {
        let check = TempoCheck {
            songs: 100,
            agreeing: 94,
            version: TEMPO_VERSION,
        };

        assert!(!check.allows_writing());
    }

    #[test]
    fn agreement_at_95_percent_allows_writing() {
        let check = TempoCheck {
            songs: 100,
            agreeing: 95,
            version: TEMPO_VERSION,
        };

        assert!(check.allows_writing());
    }

    #[test]
    fn a_check_from_an_older_version_does_not_allow_writing() {
        let check = TempoCheck {
            songs: 100,
            agreeing: 100,
            version: TEMPO_VERSION - 1,
        };

        assert!(!check.allows_writing());
    }

    #[test]
    fn no_songs_checked_does_not_allow_writing() {
        let check = TempoCheck {
            songs: 0,
            agreeing: 0,
            version: TEMPO_VERSION,
        };

        assert!(!check.allows_writing());
    }
}

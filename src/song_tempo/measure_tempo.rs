//! Choose and grade every song's measured tempo, and check how often sure
//! tempos agree with file BPMs.
//!
//! Cheap enough to run whole after every read of the home and every listening
//! pass: it works on stored analysis and embeddings, not on audio.

use anyhow::Result;
use std::collections::HashMap;

use crate::catalog::TrackId;
use crate::embedding::repository::EmbeddingRepository;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::song_tempo::grade::{Grade, MeasuredTempo};
use crate::song_tempo::neighbour_vote::{Voter, neighbour_tempo};
use crate::song_tempo::repository::{TempoCheck, TempoRepository};

/// Version of the octave choice and grading, stored with each result.
pub const TEMPO_VERSION: i64 = 1;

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

        let measured: Vec<_> = FeatureRepository::new(conn)
            .all()?
            .into_iter()
            .map(|(track_id, _, features)| {
                let vote = embeddings
                    .get(&track_id)
                    .and_then(|embedding| neighbour_tempo(track_id, embedding, &voters));
                (track_id, MeasuredTempo::choose((&features).into(), vote))
            })
            .collect();

        let check = check_against_files(&measured, &voters);
        tempos.replace_all(&measured, TEMPO_VERSION)?;
        tempos.save_check(check)?;
        Ok(check)
    }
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

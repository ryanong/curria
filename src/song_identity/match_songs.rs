//! After new tracks are analyzed and heard, give each hidden song that turns
//! up again its new identity, so it comes back with what it kept.

use anyhow::Result;

use crate::infra::db::Db;
use crate::song_identity::pair_copies::{SameSong, pair_copies};
use crate::song_identity::repository::{MatchRepository, PrintedTrack};
use crate::song_identity::same_song::Verdict;

/// A hidden song and a new one that share a recording but not a sound.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnclearPair {
    pub hidden: String,
    pub new: String,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchReport {
    /// Hidden songs shown again under a new identity.
    pub matched: usize,
    /// Every unclear pair still waiting, this run's and earlier ones.
    pub unclear: Vec<UnclearPair>,
}

pub struct MatchSongs<'a> {
    db: &'a Db,
}

impl<'a> MatchSongs<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self) -> Result<MatchReport> {
        let tx = self.db.write_transaction()?;
        let repository = MatchRepository::new(&tx);
        let new_tracks = repository.new_tracks()?;
        let hidden_tracks = repository.hidden_tracks()?;
        let (same, unclear) = compare(&new_tracks, &hidden_tracks);
        let pairs = pair_copies(&same);
        for pair in &pairs {
            repository.merge(pair.hidden, pair.new)?;
        }
        for (hidden, new) in unclear {
            if !pairs.iter().any(|p| p.hidden == hidden || p.new == new) {
                repository.add_unclear(hidden, new)?;
            }
        }
        let checked: Vec<_> = new_tracks
            .iter()
            .map(|track| track.id)
            .filter(|id| !pairs.iter().any(|p| p.new == *id))
            .collect();
        repository.mark_checked(&checked)?;
        let report = MatchReport {
            matched: pairs.len(),
            unclear: repository
                .unclear()?
                .into_iter()
                .map(|(hidden, new)| UnclearPair { hidden, new })
                .collect(),
        };
        tx.commit()?;
        Ok(report)
    }
}

type Unclear = (crate::catalog::TrackId, crate::catalog::TrackId);

fn compare(
    new_tracks: &[PrintedTrack],
    hidden_tracks: &[PrintedTrack],
) -> (Vec<SameSong>, Vec<Unclear>) {
    let mut same = Vec::new();
    let mut unclear = Vec::new();
    for new in new_tracks {
        for hidden in hidden_tracks {
            match hidden.print.judge(&new.print) {
                Verdict::Same => same.push(SameSong {
                    hidden: hidden.id,
                    hidden_path: hidden.path.clone(),
                    new: new.id,
                    new_path: new.path.clone(),
                }),
                Verdict::Unclear => unclear.push((hidden.id, new.id)),
                Verdict::Different => {}
            }
        }
    }
    (same, unclear)
}

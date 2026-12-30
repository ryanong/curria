//! Offer the user's tempos and measured ones to the home: one waiting change
//! per song that has no BPM there, or has one curria wrote that the user has
//! since corrected. Nothing is written until the user approves them.

use anyhow::{Result, bail};
use std::collections::HashSet;

use crate::catalog::home::HomeRepository;
use crate::catalog::waiting_changes::{HomeChange, WaitingChanges};
use crate::catalog::{CatalogRepository, TrackId};
use crate::infra::db::Db;
use crate::song_tempo::bpms_to_offer::{BpmsToOffer, OfferedBpm};
use crate::song_tempo::repository::{TempoCheck, TempoRepository};

/// Which BPMs to queue. Each kind is only queued when the user asks for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BpmKind {
    /// Those the user set, and sure measured ones.
    Sure,
    Estimated,
}

impl BpmKind {
    fn covers(self, offered: &OfferedBpm) -> bool {
        offered.is_estimate == (self == Self::Estimated)
    }
}

/// Whether measured BPMs can be offered to the home now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BpmOffer {
    /// This many songs would get a BPM of each kind.
    Ready { sure: usize, estimated: usize },
    /// No home, or one curria cannot give BPMs to.
    HomeCannot,
    /// Sure tempos did not agree with file BPMs often enough.
    NotReliable,
}

pub struct QueueBpmWrites<'a> {
    db: &'a Db,
}

impl<'a> QueueBpmWrites<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn offer(&self) -> Result<BpmOffer> {
        let takes_bpm = HomeRepository::new(self.db.conn())
            .home()?
            .is_some_and(|home| home.takes_bpm());
        if !takes_bpm {
            return Ok(BpmOffer::HomeCannot);
        }
        let check = TempoRepository::new(self.db.conn()).check()?;
        if !check.as_ref().is_some_and(TempoCheck::allows_writing) {
            return Ok(BpmOffer::NotReliable);
        }
        Ok(BpmOffer::Ready {
            sure: self.songs_to_offer(BpmKind::Sure)?.len(),
            estimated: self.songs_to_offer(BpmKind::Estimated)?.len(),
        })
    }

    /// Queue a change for each song with a BPM of this kind on offer, returning
    /// how many.
    pub fn run(&self, kind: BpmKind) -> Result<usize> {
        if !matches!(self.offer()?, BpmOffer::Ready { .. }) {
            bail!("Measured BPMs cannot be written to this music library now");
        }
        let waiting = WaitingChanges::new(self.db);
        let songs = self.songs_to_offer(kind)?;
        for (song, title, offered) in &songs {
            waiting.queue(&HomeChange::SetBpm {
                song: *song,
                title: title.clone(),
                bpm: offered.bpm,
                is_estimate: offered.is_estimate,
                replaces: offered.replaces,
            })?;
        }
        Ok(songs.len())
    }

    /// Songs in the home with a BPM of this kind to offer, and none waiting.
    fn songs_to_offer(&self, kind: BpmKind) -> Result<Vec<(TrackId, String, OfferedBpm)>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let offers = BpmsToOffer::read(self.db.conn())?;
        let already_waiting = self.waiting_songs()?;
        let mut songs = Vec::new();
        for track in catalog.tracks()? {
            let song = track.id();
            let Some(offered) = offers.for_track(&track).filter(|bpm| kind.covers(bpm)) else {
                continue;
            };
            if already_waiting.contains(&song) || catalog.home_track_id(song)?.is_none() {
                continue;
            }
            songs.push((song, track.display_title().to_string(), offered));
        }
        songs.sort_by_key(|(song, ..)| *song);
        Ok(songs)
    }

    fn waiting_songs(&self) -> Result<HashSet<TrackId>> {
        Ok(WaitingChanges::new(self.db)
            .list()?
            .into_iter()
            .filter_map(|waiting| match waiting.change {
                HomeChange::SetBpm { song, .. } => Some(song),
                _ => None,
            })
            .collect())
    }
}

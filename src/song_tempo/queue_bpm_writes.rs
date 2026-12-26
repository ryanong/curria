//! Offer sure measured tempos to the home: one waiting change per song that
//! has no BPM there. Nothing is written until the user approves them.

use anyhow::{Result, bail};
use std::collections::HashSet;

use crate::catalog::home::HomeRepository;
use crate::catalog::waiting_changes::{HomeChange, WaitingChanges};
use crate::catalog::{CatalogRepository, TrackId};
use crate::infra::db::Db;
use crate::song_tempo::grade::Grade;
use crate::song_tempo::repository::{TempoCheck, TempoRepository};

/// Whether measured BPMs can be offered to the home now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BpmOffer {
    /// This many songs would get a BPM.
    Ready { songs: usize },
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
            songs: self.songs_to_offer()?.len(),
        })
    }

    /// Queue a change for each song on offer, returning how many.
    pub fn run(&self) -> Result<usize> {
        if !matches!(self.offer()?, BpmOffer::Ready { .. }) {
            bail!("Measured BPMs cannot be written to this music library now");
        }
        let waiting = WaitingChanges::new(self.db);
        let songs = self.songs_to_offer()?;
        for (song, title, bpm) in &songs {
            waiting.queue(&HomeChange::SetBpm {
                song: *song,
                title: title.clone(),
                bpm: *bpm,
            })?;
        }
        Ok(songs.len())
    }

    /// Sure songs in the home with no BPM there and no BPM change waiting.
    fn songs_to_offer(&self) -> Result<Vec<(TrackId, String, u32)>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let already_waiting = self.waiting_songs()?;
        let mut offered = Vec::new();
        for (song, tempo) in TempoRepository::new(self.db.conn()).all()? {
            let (Grade::Sure, Some(bpm)) = (tempo.grade, tempo.bpm) else {
                continue;
            };
            if already_waiting.contains(&song) || !self.is_in_home(&catalog, song)? {
                continue;
            }
            let Some(track) = catalog.track(song)? else {
                continue;
            };
            if track.tags.bpm.is_some_and(|bpm| bpm > 0.0) {
                continue;
            }
            let title = track.display_title().to_string();
            offered.push((song, title, bpm.round() as u32));
        }
        offered.sort_by_key(|(song, ..)| *song);
        Ok(offered)
    }

    /// The home holds the song now.
    fn is_in_home(&self, catalog: &CatalogRepository, song: TrackId) -> Result<bool> {
        Ok(catalog.home_track_id(song)?.is_some() && catalog.is_present(song)?)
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

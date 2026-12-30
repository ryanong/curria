//! Which BPM each song has to offer the home: the user's first, otherwise a
//! measured one.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashMap;

use crate::catalog::{Track, TrackId};
use crate::song_tempo::grade::{Grade, MeasuredTempo};
use crate::song_tempo::repository::{TempoCheck, TempoRepository};
use crate::song_tempo::shown_tempo::WrittenBpm;

pub struct BpmsToOffer {
    chosen: HashMap<TrackId, u32>,
    written: HashMap<TrackId, WrittenBpm>,
    /// Empty while measured tempos are not reliable enough to write.
    measured: HashMap<TrackId, MeasuredTempo>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfferedBpm {
    pub bpm: u32,
    pub is_estimate: bool,
    /// The BPM curria wrote before, for this one to correct.
    pub replaces: Option<u32>,
}

impl BpmsToOffer {
    pub fn read(conn: &Connection) -> Result<Self> {
        let tempos = TempoRepository::new(conn);
        let is_reliable = tempos
            .check()?
            .as_ref()
            .is_some_and(TempoCheck::allows_writing);
        Ok(Self {
            chosen: tempos.chosen()?,
            written: tempos.written()?,
            measured: if is_reliable {
                tempos.all()?
            } else {
                HashMap::new()
            },
        })
    }

    /// `None` for a song that has a BPM already, unless curria wrote it and the
    /// user has set another since.
    pub fn for_track(&self, track: &Track) -> Option<OfferedBpm> {
        match track.tags.bpm.filter(|bpm| *bpm > 0.0) {
            Some(home_bpm) => self.correction(track.id(), home_bpm),
            None => self
                .chosen_for(track.id())
                .or_else(|| self.measured_for(track.id())),
        }
    }

    fn correction(&self, song: TrackId, home_bpm: f64) -> Option<OfferedBpm> {
        self.written
            .get(&song)
            .filter(|written| written.bpm == home_bpm)?;
        let offered = self.chosen_for(song)?;
        (f64::from(offered.bpm) != home_bpm).then_some(OfferedBpm {
            replaces: Some(home_bpm.round() as u32),
            ..offered
        })
    }

    fn chosen_for(&self, song: TrackId) -> Option<OfferedBpm> {
        self.chosen.get(&song).map(|&bpm| OfferedBpm {
            bpm,
            is_estimate: false,
            replaces: None,
        })
    }

    fn measured_for(&self, song: TrackId) -> Option<OfferedBpm> {
        let tempo = self.measured.get(&song)?;
        Some(OfferedBpm {
            bpm: tempo.bpm?.round() as u32,
            is_estimate: tempo.grade == Grade::Estimate,
            replaces: None,
        })
    }
}

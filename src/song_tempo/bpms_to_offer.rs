//! Which BPM each song has to offer the home: the user's first, otherwise a
//! sure measured one.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashMap;

use crate::catalog::{Track, TrackId};
use crate::song_tempo::grade::{Grade, MeasuredTempo};
use crate::song_tempo::repository::{TempoCheck, TempoRepository};

pub struct BpmsToOffer {
    chosen: HashMap<TrackId, u32>,
    /// Empty while measured tempos are not reliable enough to write.
    measured: HashMap<TrackId, MeasuredTempo>,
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
            measured: if is_reliable {
                tempos.all()?
            } else {
                HashMap::new()
            },
        })
    }

    /// `None` for a song that has a BPM already.
    pub fn for_track(&self, track: &Track) -> Option<u32> {
        if track.tags.bpm.is_some_and(|bpm| bpm > 0.0) {
            return None;
        }
        let chosen = self.chosen.get(&track.id()).copied();
        chosen.or_else(|| self.sure_measured(track.id()))
    }

    fn sure_measured(&self, song: TrackId) -> Option<u32> {
        let tempo = self.measured.get(&song)?;
        let bpm = tempo.bpm.filter(|_| tempo.grade == Grade::Sure)?;
        Some(bpm.round() as u32)
    }
}

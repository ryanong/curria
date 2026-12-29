//! Rank the songs not in a set by how well they go beside a song in it.

use anyhow::{Result, anyhow};

use crate::catalog::{CatalogRepository, TrackId};
use crate::infra::db::Db;
use crate::sets::next_song_fit::{fit_after, fit_before, fit_between};
use crate::sets::set::Set;
use crate::sets::song_traits::LoadSongTraits;

/// Which question the ranking answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextMode {
    /// What ends where the selected song opens.
    Before,
    /// What sounds like the selected song.
    After,
    /// What opens where the selected song ends and ends where the next opens.
    Between,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RankedSong {
    pub id: TrackId,
    /// From 0 to 100.
    pub fit: u8,
}

pub struct RankNextSongs<'a> {
    db: &'a Db,
}

impl<'a> RankNextSongs<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Shown songs not in `set`, best fit first. Between falls back to After when
    /// `selected` is the set's last song.
    pub fn run(&self, set: &Set, selected: TrackId, mode: NextMode) -> Result<Vec<RankedSong>> {
        let traits = LoadSongTraits::new(self.db).run()?;
        let shown = CatalogRepository::new(self.db.conn()).shown_ids()?;
        let in_set: Vec<TrackId> = set.songs().collect();
        let beside = traits
            .get(&selected)
            .ok_or_else(|| anyhow!("song {selected:?} has not been listened to"))?;
        let next = match mode {
            NextMode::Between => song_after(&in_set, selected).and_then(|id| traits.get(&id)),
            NextMode::Before | NextMode::After => None,
        };
        let mut ranked: Vec<RankedSong> = traits
            .iter()
            .filter(|(id, _)| shown.contains(id) && !in_set.contains(id))
            .map(|(id, song)| RankedSong {
                id: *id,
                fit: match (mode, next) {
                    (NextMode::Before, _) => fit_before(beside, song),
                    (_, Some(next)) => fit_between(beside, next, song),
                    (_, None) => fit_after(beside, song),
                },
            })
            .collect();
        ranked.sort_by(|a, b| b.fit.cmp(&a.fit).then(a.id.0.cmp(&b.id.0)));
        Ok(ranked)
    }
}

fn song_after(songs: &[TrackId], selected: TrackId) -> Option<TrackId> {
    let place = songs.iter().position(|id| *id == selected)?;
    songs.get(place + 1).copied()
}

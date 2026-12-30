//! Set a song's tempo to what the user says it is, or take that back.
//! Nothing is written to the file or the home.

use anyhow::{Context, Result, bail};
use rusqlite::Connection;
use std::ops::RangeInclusive;

use crate::catalog::waiting_changes::{HomeChange, WaitingChanges};
use crate::catalog::{CatalogRepository, TrackId};
use crate::infra::db::Db;
use crate::song_tempo::bpms_to_offer::BpmsToOffer;
use crate::song_tempo::repository::TempoRepository;

/// The tempos a song can be set to, in BPM.
pub const CHOOSABLE_BPM: RangeInclusive<u32> = 30..=300;

pub struct ChooseTempo<'a> {
    db: &'a Db,
}

impl<'a> ChooseTempo<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Set the tempo of a song and its copies.
    pub fn set(&self, song: TrackId, bpm: u32) -> Result<()> {
        if !CHOOSABLE_BPM.contains(&bpm) {
            bail!(
                "A tempo is from {} to {} BPM",
                CHOOSABLE_BPM.start(),
                CHOOSABLE_BPM.end()
            );
        }
        self.for_each_copy(song, |tempos, copy| tempos.choose(copy, bpm))
    }

    /// Go back to the BPM the song and its copies would otherwise show.
    pub fn take_back(&self, song: TrackId) -> Result<()> {
        self.for_each_copy(song, |tempos, copy| tempos.forget_chosen(copy))
    }

    fn for_each_copy(
        &self,
        song: TrackId,
        change: impl Fn(&TempoRepository, TrackId) -> Result<()>,
    ) -> Result<()> {
        let tx = self.db.write_transaction()?;
        let copies = copies_of(&tx, song)?;
        let tempos = TempoRepository::new(&tx);
        for &copy in &copies {
            change(&tempos, copy)?;
        }
        update_waiting_bpms(&tx, &copies)?;
        tx.commit()?;
        Ok(())
    }
}

/// Every track of the same song, `song` itself included.
fn copies_of(conn: &Connection, song: TrackId) -> Result<Vec<TrackId>> {
    let keys = CatalogRepository::new(conn).song_keys()?;
    let key = keys
        .get(&song)
        .with_context(|| format!("Song {song} is not in the library"))?;
    Ok(keys
        .iter()
        .filter(|(_, other)| *other == key)
        .map(|(&copy, _)| copy)
        .collect())
}

/// Bring the BPM changes waiting for these songs in step with their tempos. A
/// change asked for as sure is dropped rather than turned into an estimate.
fn update_waiting_bpms(conn: &Connection, songs: &[TrackId]) -> Result<()> {
    let waiting = WaitingChanges::over(conn);
    let catalog = CatalogRepository::new(conn);
    let offers = BpmsToOffer::read(conn)?;
    for change in waiting.list()? {
        let HomeChange::SetBpm {
            song,
            title,
            is_estimate: asked_for_estimate,
            ..
        } = change.change
        else {
            continue;
        };
        if !songs.contains(&song) {
            continue;
        }
        let offered = catalog
            .track(song)?
            .and_then(|track| offers.for_track(&track))
            .filter(|offered| asked_for_estimate || !offered.is_estimate);
        match offered {
            Some(offered) => {
                let updated = HomeChange::SetBpm {
                    song,
                    title,
                    bpm: offered.bpm,
                    is_estimate: offered.is_estimate,
                    replaces: offered.replaces,
                };
                waiting.replace(change.id, &updated)?;
            }
            None => waiting.discard(change.id)?,
        }
    }
    Ok(())
}

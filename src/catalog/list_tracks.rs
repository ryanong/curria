//! List the library's tracks with their labels.

use anyhow::Result;

use crate::catalog::{CatalogRepository, Label, Track};
use crate::infra::db::Db;

/// The order tracks are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackOrder {
    /// Import order.
    Id,
    Title,
    Artist,
    /// Tag BPM, ascending.
    Bpm,
}

impl TrackOrder {
    /// Parse a sort field name; anything unrecognised keeps import order.
    pub fn parse(field: Option<&str>) -> Self {
        match field {
            Some("title") => Self::Title,
            Some("artist") => Self::Artist,
            Some("bpm") => Self::Bpm,
            _ => Self::Id,
        }
    }
}

/// One listed track and every label it carries.
#[derive(Debug, Clone)]
pub struct ListedTrack {
    pub track: Track,
    pub labels: Vec<Label>,
}

pub struct ListTracks<'a> {
    db: &'a Db,
}

impl<'a> ListTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Every track, or only those carrying `label` from any source.
    pub fn run(&self, label: Option<&str>, order: TrackOrder) -> Result<Vec<ListedTrack>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let mut tracks = match label {
            Some(label) => catalog.tracks_with_label(label)?,
            None => catalog.tracks()?,
        };
        sort(&mut tracks, order);

        tracks
            .into_iter()
            .map(|track| {
                let labels = catalog.labels_for(track.id())?;
                Ok(ListedTrack { track, labels })
            })
            .collect()
    }
}

fn sort(tracks: &mut [Track], order: TrackOrder) {
    match order {
        TrackOrder::Id => {}
        TrackOrder::Title => tracks.sort_by(|a, b| a.tags.title.cmp(&b.tags.title)),
        TrackOrder::Artist => tracks.sort_by(|a, b| a.tags.artist.cmp(&b.tags.artist)),
        TrackOrder::Bpm => tracks.sort_by(|a, b| {
            a.tags
                .bpm
                .partial_cmp(&b.tags.bpm)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
    }
}

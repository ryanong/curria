//! List the library's tracks with their labels and the latest model scores
//! behind them.

use anyhow::Result;
use std::collections::HashMap;

use crate::catalog::{CatalogRepository, Label, Track};
use crate::features::intensity::IntensityCurve;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::modeling::scores::{LabelScore, ScoreRepository};
use crate::song_tempo::{ShownTempo, TempoRepository};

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

/// One listed track, every label row it has, and its latest score per label.
#[derive(Debug, Clone)]
pub struct ListedTrack {
    pub track: Track,
    pub labels: Vec<Label>,
    pub scores: HashMap<String, LabelScore>,
    /// How intense the track is from start to end; `None` until measured.
    pub intensity: Option<IntensityCurve>,
    /// Its key on the Camelot wheel, where the analysis is confident of it.
    pub camelot: Option<String>,
    /// The BPM to show: the file's, or a measured one.
    pub tempo: Option<ShownTempo>,
}

impl ListedTrack {
    /// Whether a label is an unrated suggestion from a model that had not
    /// proved itself ready for it: kept, but not presented alongside a ready
    /// label's verdict as though the two carried the same authority.
    pub fn is_provisional_suggestion(&self, label: &Label) -> bool {
        label.fit.is_none()
            && self
                .scores
                .get(&label.name)
                .is_some_and(|score| score.provisional)
    }
}

pub struct ListTracks<'a> {
    db: &'a Db,
}

impl<'a> ListTracks<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Every track, or only those belonging to `label`.
    pub fn run(&self, label: Option<&str>, order: TrackOrder) -> Result<Vec<ListedTrack>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let mut tracks = match label {
            Some(label) => catalog.tracks_with_label(label)?,
            None => catalog.tracks()?,
        };
        sort(&mut tracks, order);
        self.with_details(tracks)
    }

    /// Tracks with no rating for any label, most recently added first.
    pub fn unrated(&self) -> Result<Vec<ListedTrack>> {
        self.with_details(CatalogRepository::new(self.db.conn()).unrated_tracks()?)
    }

    fn with_details(&self, tracks: Vec<Track>) -> Result<Vec<ListedTrack>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let scores = ScoreRepository::new(self.db.conn());
        let ids: Vec<_> = tracks.iter().map(Track::id).collect();
        let mut curves = IntensityRepository::new(self.db.conn()).for_tracks(&ids)?;
        let mut camelots = FeatureRepository::new(self.db.conn()).camelot_keys()?;
        let measured = TempoRepository::new(self.db.conn()).all()?;

        tracks
            .into_iter()
            .map(|track| {
                let labels = catalog.labels_for(track.id())?;
                let scores = scores.latest_for(track.id())?;
                let intensity = curves.remove(&track.id());
                let camelot = camelots.remove(&track.id());
                let tempo = ShownTempo::of(track.tags.bpm, measured.get(&track.id()));
                Ok(ListedTrack {
                    track,
                    labels,
                    scores,
                    intensity,
                    camelot,
                    tempo,
                })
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

//! List the library's tracks with their labels and the latest model scores
//! behind them.

use anyhow::Result;
use std::collections::HashMap;

use crate::catalog::{CatalogRepository, Label, LabelRepository, Track};
use crate::features::MusicalKey;
use crate::features::intensity::IntensityCurve;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;
use crate::infra::db::Db;
use crate::modeling::scores::{LabelScore, ScoreRepository};
use crate::song_tempo::{ShownBpm, TempoRepository};
use crate::sound_tags::repository::SoundTagRepository;

/// The order tracks are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackOrder {
    /// Import order.
    Id,
    Title,
    Artist,
    /// The BPM shown, ascending, after songs with no number.
    Bpm,
}

/// One listed track, every label row it has, and its latest score per label.
#[derive(Debug, Clone)]
pub struct ListedTrack {
    pub track: Track,
    pub labels: Vec<Label>,
    pub scores: HashMap<String, LabelScore>,
    /// The saved sound tags it has, by name.
    pub sound_tags: Vec<String>,
    /// How intense the track is from start to end; `None` until measured.
    pub intensity: Option<IntensityCurve>,
    /// Its measured key, where the analysis is confident of it.
    pub key: Option<MusicalKey>,
    /// The BPM to show: the user's, the file's, or a measured one.
    pub tempo: ShownBpm,
    /// When the user hid it, as SQLite wrote it (UTC); `None` while shown.
    pub hidden_at: Option<String>,
}

impl ListedTrack {
    pub fn is_hidden(&self) -> bool {
        self.hidden_at.is_some()
    }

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

    /// Every track, hidden ones marked so, or only the shown ones belonging to
    /// `label`.
    pub fn run(&self, label: Option<&str>, order: TrackOrder) -> Result<Vec<ListedTrack>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let tracks = match label {
            Some(label) => catalog.tracks_with_label(label)?,
            None => catalog.tracks()?,
        };
        let mut listed = self.with_details(tracks)?;
        sort(&mut listed, order);
        Ok(listed)
    }

    /// Shown tracks with no rating for any label, most recently added first.
    pub fn unrated(&self) -> Result<Vec<ListedTrack>> {
        self.with_details(CatalogRepository::new(self.db.conn()).unrated_tracks()?)
    }

    fn with_details(&self, tracks: Vec<Track>) -> Result<Vec<ListedTrack>> {
        let label_repository = LabelRepository::new(self.db.conn());
        let scores = ScoreRepository::new(self.db.conn());
        let ids: Vec<_> = tracks.iter().map(Track::id).collect();
        let measured = IntensityRepository::new(self.db.conn()).for_tracks(&ids)?;
        let mut keys = FeatureRepository::new(self.db.conn()).sure_keys()?;
        let tempos = TempoRepository::new(self.db.conn()).shown()?;
        let mut hidden = CatalogRepository::new(self.db.conn()).hidden()?;
        let mut sound_tags = SoundTagRepository::new(self.db.conn()).terms_by_song()?;

        tracks
            .into_iter()
            .map(|track| {
                let labels = label_repository.labels_for(track.id())?;
                let scores = scores.latest_for(track.id())?;
                let tempo = tempos.get(&track.id()).copied().unwrap_or_default();
                let intensity = measured
                    .get(&track.id())
                    .map(|measured| measured.at_tempo(tempo.bpm()));
                let key = keys.remove(&track.id());
                let hidden_at = hidden.remove(&track.id());
                let sound_tags = sound_tags.remove(&track.id()).unwrap_or_default();
                Ok(ListedTrack {
                    track,
                    labels,
                    scores,
                    sound_tags,
                    intensity,
                    key,
                    tempo,
                    hidden_at,
                })
            })
            .collect()
    }
}

fn sort(songs: &mut [ListedTrack], order: TrackOrder) {
    match order {
        TrackOrder::Id => {}
        TrackOrder::Title => songs.sort_by(|a, b| a.track.tags.title.cmp(&b.track.tags.title)),
        TrackOrder::Artist => songs.sort_by(|a, b| a.track.tags.artist.cmp(&b.track.tags.artist)),
        TrackOrder::Bpm => songs.sort_by(|a, b| a.tempo.compare(b.tempo)),
    }
}

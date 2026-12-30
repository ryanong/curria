//! What the user narrows songs by, the same in the Library and beside a set.
//! Each place has filters of its own. They hold only what was chosen; the
//! songs to fit and the songs in sets are given when they are asked.

mod bpm_filter;
mod fitted_to;
mod key_filter;
mod length_filter;
mod tag_filter;
#[cfg(test)]
mod tests;

use std::collections::HashSet;

use curria::ListedTrack;
use curria::catalog::TrackId;
use curria::infra::config::KeyNotation;
use curria::sets::IntensityLevel;

pub use bpm_filter::{BpmChoice, BpmFilter, BpmRange, close_words};
pub use fitted_to::FittedTo;
pub use key_filter::KeyFilter;
pub use length_filter::LengthFilter;
pub use tag_filter::{TagFilter, TagMatch};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilterKind {
    Key,
    Bpm,
    Intensity,
    Length,
    Tags,
    NotInASet,
}

impl FilterKind {
    pub const ALL: [Self; 6] = [
        Self::Key,
        Self::Bpm,
        Self::Intensity,
        Self::Length,
        Self::Tags,
        Self::NotInASet,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Key => "Key",
            Self::Bpm => "BPM",
            Self::Intensity => "Intensity",
            Self::Length => "Length",
            Self::Tags => "Tags",
            Self::NotInASet => "Not in a set",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SongFilters {
    pub key: KeyFilter,
    pub bpm: BpmFilter,
    pub intensity: Option<IntensityLevel>,
    pub length: Option<LengthFilter>,
    pub tags: TagFilter,
    pub not_in_a_set: bool,
}

impl SongFilters {
    pub fn is_on(&self, fitted: &FittedTo) -> bool {
        FilterKind::ALL
            .into_iter()
            .any(|kind| self.is_kind_on(kind, fitted))
    }

    pub fn is_kind_on(&self, kind: FilterKind, fitted: &FittedTo) -> bool {
        match kind {
            FilterKind::Key => self.key.is_on(fitted),
            FilterKind::Bpm => self.bpm.is_on(fitted),
            FilterKind::Intensity => self.intensity.is_some(),
            FilterKind::Length => self.length.is_some(),
            FilterKind::Tags => self.tags.is_on(),
            FilterKind::NotInASet => self.not_in_a_set,
        }
    }

    /// What is chosen, for a filter that is on, or else the filter's name.
    pub fn words(&self, kind: FilterKind, fitted: &FittedTo, notation: KeyNotation) -> String {
        if !self.is_kind_on(kind, fitted) {
            return kind.name().into();
        }
        match kind {
            FilterKind::Key => self.key.words(notation),
            FilterKind::Bpm => self.bpm.words(fitted),
            FilterKind::Intensity => self
                .intensity
                .map(|level| format!("Level {}", level.number()))
                .unwrap_or_default(),
            FilterKind::Length => self.length.map_or("", LengthFilter::short_name).into(),
            FilterKind::Tags => self.tags.words(),
            FilterKind::NotInASet => kind.name().into(),
        }
    }

    /// Whether the song passes every filter; `in_sets` are the songs that Not
    /// in a set leaves out.
    pub fn keeps(&self, song: &ListedTrack, fitted: &FittedTo, in_sets: &HashSet<TrackId>) -> bool {
        self.key.keeps(song, fitted)
            && self.bpm.keeps(song, fitted)
            && self.keeps_intensity(song)
            && self.length.is_none_or(|length| length.keeps(song))
            && self.tags.keeps(song)
            && !(self.not_in_a_set && in_sets.contains(&song.track.id()))
    }

    fn keeps_intensity(&self, song: &ListedTrack) -> bool {
        let level = song
            .intensity
            .map(|curve| IntensityLevel::of(curve.overall()));
        self.intensity.is_none_or(|wanted| level == Some(wanted))
    }
}

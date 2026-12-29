//! What is listed beside a set: songs to go before its selected song, after it
//! or between it and the next, or the whole library whatever is selected.

use curria::ListedTrack;
use curria::infra::config_file::ConfigFile;
use curria::sets::NextMode;

use super::{Area, LibraryState};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WhatNext {
    Before,
    #[default]
    After,
    Between,
    WholeLibrary,
}

impl WhatNext {
    pub const ALL: [Self; 4] = [Self::Before, Self::After, Self::Between, Self::WholeLibrary];

    pub fn name(self) -> &'static str {
        match self {
            Self::Before => "Before this song",
            Self::After => "After this song",
            Self::Between => "Between this and next",
            Self::WholeLibrary => "Whole library",
        }
    }

    /// The name beside the song or songs it is about.
    pub fn short_name(self) -> &'static str {
        match self {
            Self::Before => "Before",
            Self::After => "After",
            Self::Between => "Between",
            Self::WholeLibrary => self.name(),
        }
    }

    /// Only Whole library says nothing of a song, so only it is kept.
    pub(super) fn in_another_set(self) -> Self {
        match self {
            Self::WholeLibrary => Self::WholeLibrary,
            Self::Before | Self::After | Self::Between => Self::After,
        }
    }

    /// The question to rank songs by; the whole library is not ranked.
    pub(super) fn ranking_mode(self) -> Option<NextMode> {
        match self {
            Self::Before => Some(NextMode::Before),
            Self::After => Some(NextMode::After),
            Self::Between => Some(NextMode::Between),
            Self::WholeLibrary => None,
        }
    }
}

impl LibraryState {
    /// The choice in force: with no song after the selected one, Between
    /// falls back to After.
    pub fn what_next(&self) -> WhatNext {
        match self.set.what_next() {
            chosen if self.can_choose(chosen) => chosen,
            _ => WhatNext::After,
        }
    }

    /// Between needs a song after the selected one.
    pub fn can_choose(&self, what_next: WhatNext) -> bool {
        what_next != WhatNext::Between || self.song_after_selected().is_some()
    }

    pub fn choose_what_next(&mut self, what_next: WhatNext) {
        self.set.choose_what_next(what_next);
        self.keep_whole_library(what_next == WhatNext::WholeLibrary);
        self.rebuild_shown();
    }

    /// The set's selected song, when the set is in sight.
    fn selected_in_sight(&self) -> Option<&ListedTrack> {
        if self.set.is_hidden() || !matches!(self.navigation.current(), Area::Set(_)) {
            return None;
        }
        self.tracks.find(self.set.selected()?)
    }

    /// The song the listed ones are compared with: the set's selected song,
    /// unless the whole library is chosen. Outside a set, songs are listed
    /// for themselves, not for what they could follow.
    pub fn compared_song(&self) -> Option<&ListedTrack> {
        self.selected_in_sight()
            .filter(|_| self.set.what_next() != WhatNext::WholeLibrary)
    }

    /// The song after the selected one, whatever is chosen.
    pub fn song_after_selected(&self) -> Option<&ListedTrack> {
        let selected = self.selected_in_sight()?.track.id();
        let next = self.set.set()?.song_beside(selected, true)?;
        self.tracks.find(next)
    }

    /// Start with Whole library when the config file says so.
    pub(super) fn restore_whole_library(&mut self) {
        if self.settings.config().sets.whole_library {
            self.set.choose_what_next(WhatNext::WholeLibrary);
        }
    }

    /// Remember Whole library for the next start, if there is a config file.
    fn keep_whole_library(&mut self, on: bool) {
        if self.settings.config().sets.whole_library == on {
            return;
        }
        let Some(file) = self.settings.config_file.clone() else {
            return;
        };
        match ConfigFile::at(&file).set("sets", "whole_library", on) {
            Ok(()) => self.reload_settings_file(),
            Err(error) => self.warn(format!("Could not remember the choice: {error:#}")),
        }
    }
}

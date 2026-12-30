//! The filters of the Library and those beside a set. Each narrows only its
//! own songs, and what the user does to filters goes to the place in sight.

use std::collections::HashSet;
use std::sync::Arc;

use curria::ListedTrack;
use curria::catalog::TrackId;

use super::{Area, FittedTo, LibraryState, SongFilters, WhatNext};

impl LibraryState {
    pub fn is_beside_a_set(&self) -> bool {
        matches!(self.navigation.current(), Area::Set(_))
    }

    /// The filters of the place in sight.
    pub fn filters(&self) -> &SongFilters {
        if self.is_beside_a_set() {
            self.set.filters()
        } else {
            self.tracks.filters()
        }
    }

    pub fn change_filters(&mut self, change: impl FnOnce(&mut SongFilters)) {
        if self.is_beside_a_set() {
            change(self.set.filters_mut());
        } else {
            self.tracks.change_filters(change);
        }
        self.rebuild_shown();
    }

    pub fn clear_filters(&mut self) {
        self.change_filters(|filters| *filters = SongFilters::default());
    }

    pub fn has_filters_on(&self) -> bool {
        self.filters().is_on(&self.fitted_to())
    }

    /// The songs that those listed must go beside, one or two of them; none
    /// in the Library, nor with Whole library chosen.
    pub fn songs_to_fit(&self) -> Vec<&ListedTrack> {
        let next = self
            .song_after_selected()
            .filter(|_| self.what_next() == WhatNext::Between);
        self.compared_song()
            .into_iter()
            .flat_map(|from| std::iter::once(from).chain(next))
            .collect()
    }

    pub fn fitted_to(&self) -> FittedTo {
        FittedTo::songs(&self.songs_to_fit())
    }

    /// `songs` that pass the filters beside the set, in the same order.
    pub(super) fn within_set_filters(
        &self,
        songs: &Arc<Vec<ListedTrack>>,
    ) -> Arc<Vec<ListedTrack>> {
        let (filters, fitted) = (self.set.filters(), self.fitted_to());
        if !filters.is_on(&fitted) {
            return songs.clone();
        }
        let in_sets = self.songs_in_other_sets();
        let kept = songs
            .iter()
            .filter(|song| filters.keeps(song, &fitted, &in_sets));
        Arc::new(kept.cloned().collect())
    }

    /// Every song in a set other than the open one, as last read.
    fn songs_in_other_sets(&self) -> HashSet<TrackId> {
        let open = self.set.set().map(|set| set.id);
        self.set
            .entries()
            .iter()
            .filter(|entry| Some(entry.id) != open)
            .flat_map(|entry| entry.songs.iter().copied())
            .collect()
    }

    /// Follow a tag's change in both places, whichever is in sight.
    pub(super) fn change_every_filter(&mut self, change: impl Fn(&mut SongFilters)) {
        change(self.set.filters_mut());
        self.tracks.change_filters(change);
    }

    /// The filters are what leaves the list empty, so clearing them helps.
    pub fn filters_hide_every_song(&self) -> bool {
        self.nothing_in_open_tag().is_none()
            && self.has_filters_on()
            && !self.search.is_pending()
            && self.shown.is_empty()
    }
}

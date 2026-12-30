//! Which songs the list shows: the filters, the search, and the ranking
//! beside an open set.

use std::collections::HashSet;
use std::sync::Arc;

use curria::ListedTrack;
use curria::catalog::TrackId;

use super::{Area, LibraryState, NameRow, Scope, Search, SongFilter, TrackList, names};
use crate::workers::{QueryCommand, SearchReach};

impl LibraryState {
    pub fn search(&self) -> &Search {
        &self.search
    }

    /// The tracks the list shows: search hits while a search is active,
    /// otherwise the library, in both cases within the tag filter.
    pub fn shown_tracks(&self) -> Arc<Vec<ListedTrack>> {
        self.shown.clone()
    }

    /// The search's name matches, best first, within the filters.
    pub fn name_rows(&self) -> &[NameRow] {
        &self.name_rows
    }

    pub fn filter_by_label(&mut self, label: Option<String>) {
        self.tracks.filter_by_label(label);
        self.rebuild_shown();
    }

    pub fn filter_songs(&mut self, filter: SongFilter) {
        self.tracks.filter_songs(filter);
        self.rebuild_shown();
    }

    /// Show names, sounds or both; nothing is searched again.
    pub fn choose_scope(&mut self, scope: Scope) {
        self.search.choose_scope(scope);
    }

    /// Match names as the query is typed; sounds wait for a pause or Enter.
    /// An empty query clears the search.
    pub fn type_query(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return self.clear_search();
        }
        if query == self.search.query() {
            return;
        }
        self.search.typed(query);
        self.match_names();
        self.rebuild_shown();
    }

    /// Search the typed words by sound, once that cannot start a download.
    pub fn search_typed_by_sound(&mut self) {
        if self.is_search_ready && self.search.awaits_sounds() {
            self.search_for(self.search.query().to_string());
        }
    }

    pub fn is_search_ready(&self) -> bool {
        self.is_search_ready
    }

    pub(super) fn prepare_search(&mut self) {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::PrepareSearch { request });
    }

    /// Words typed while the text encoder was loading are searched now.
    pub(super) fn search_ready(&mut self) {
        self.is_search_ready = true;
        self.search_typed_by_sound();
    }

    /// Search within the label filter in force; an empty query clears the search.
    pub fn search_for(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            self.clear_search();
            return;
        }
        let request = self.take_request_id();
        let label = self.tracks.label_filter_in_force().map(str::to_string);
        self.search.awaiting(request, query.clone());
        self.match_names();
        self.rebuild_shown();
        self.queries.send(QueryCommand::Search {
            request,
            query,
            label,
            reach: self.search_reach(),
        });
    }

    pub fn clear_search(&mut self) {
        self.search.clear();
        self.rebuild_shown();
    }

    pub(super) fn match_names(&mut self) {
        let sound_tags = self.sounds.saved_terms();
        self.search
            .match_names(&self.names, &self.tracks, &sound_tags);
    }

    /// Every song in a set: the open set as it is now, others as last read.
    pub(super) fn songs_in_sets(&self) -> HashSet<TrackId> {
        let open = self.set.set();
        let others = self
            .set
            .entries()
            .iter()
            .filter(|entry| Some(entry.id) != open.map(|set| set.id))
            .flat_map(|entry| entry.songs.iter().copied());
        others
            .chain(open.into_iter().flat_map(|set| set.songs()))
            .collect()
    }

    fn rebuild_name_rows(&mut self) {
        let beside = self
            .set
            .set()
            .filter(|_| matches!(self.navigation.current(), Area::Set(_)));
        let fit = |song| self.suggestion_fit(song);
        let beside = beside.map(|set| names::BesideSet {
            set,
            compared: self.compared_song(),
            fit: &fit,
        });
        self.name_rows = names::name_rows(
            self.search.names(),
            &self.tracks,
            self.set.entries(),
            beside.as_ref(),
        );
    }

    /// The Filters button is only in the Library, so its filters are too.
    fn pause_filters_beside_a_set(&mut self) {
        let beside_a_set = matches!(self.navigation.current(), Area::Set(_));
        if self.tracks.pause_filters(beside_a_set) {
            self.search_again_if_filtered();
        }
    }

    /// Few of an artist's songs would be among the closest in the library.
    fn search_reach(&self) -> SearchReach {
        if self.tracks.is_narrowed() {
            SearchReach::EverySong
        } else {
            SearchReach::Closest
        }
    }

    /// The library returns only the closest songs, so hits found with the tag
    /// filter or a narrowing cannot stand for those found without it.
    fn search_again_if_filtered(&mut self) {
        if self.tracks.label_filter().is_some() || self.tracks.narrowing().is_some() {
            self.search_again();
        }
    }

    pub(super) fn search_again(&mut self) {
        if self.search.was_entered() {
            self.search_for(self.search.query().to_string());
        }
    }

    pub(super) fn rebuild_shown(&mut self) {
        self.pause_filters_beside_a_set();
        self.tracks.songs_in_sets(self.songs_in_sets());
        self.rebuild_name_rows();
        self.ask_for_ranking();
        self.shown = match self.comparison() {
            Some(comparison) => Arc::new(match self.search.hits() {
                Some(hits) => comparison.within_search(&self.tracks.within_filter(hits)),
                None => {
                    let set = self.set.set().expect("comparing needs a set");
                    comparison.across_library(self.tracks.shown(), set)
                }
            }),
            None => shown_tracks_of(&self.tracks, &self.search),
        };
    }
}

/// Search hits while a search is active, otherwise the library, within the
/// tag filter either way.
fn shown_tracks_of(tracks: &TrackList, search: &Search) -> Arc<Vec<ListedTrack>> {
    match search.hits() {
        Some(hits) => tracks.within_filter(hits),
        None if search.is_active() => Arc::default(),
        None => tracks.shown().clone(),
    }
}

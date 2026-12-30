//! Which songs the list shows: the filters, the search, and the ranking
//! beside an open set.

use std::collections::HashSet;
use std::sync::Arc;

use curria::ListedTrack;
use curria::catalog::TrackId;

use super::{Area, LibraryState, NameRow, Scope, Search, names};
use crate::workers::{QueryCommand, SearchReach};

impl LibraryState {
    pub fn search(&self) -> &Search {
        &self.search
    }

    /// The tracks the list shows: search hits while a search is active,
    /// otherwise the library, in both cases within the filters.
    pub fn shown_tracks(&self) -> Arc<Vec<ListedTrack>> {
        self.shown.clone()
    }

    /// The search's name matches, best first, within the filters.
    pub fn name_rows(&self) -> &[NameRow] {
        &self.name_rows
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

    /// Search by sound; an empty query clears the search.
    pub fn search_for(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            self.clear_search();
            return;
        }
        let request = self.take_request_id();
        let reach = self.search_reach();
        self.search.awaiting(request, query.clone());
        self.search.reaching(reach);
        self.match_names();
        self.rebuild_shown();
        self.queries.send(QueryCommand::Search {
            request,
            query,
            reach,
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

    /// Few of an artist's songs, or of those that pass the filters, would be
    /// among the closest in the library.
    fn search_reach(&self) -> SearchReach {
        let is_narrowed = !self.is_beside_a_set() && self.tracks.is_narrowed();
        if is_narrowed || self.has_filters_on() {
            SearchReach::EverySong
        } else {
            SearchReach::Closest
        }
    }

    /// Hits found for one reach cannot stand for those of the other.
    fn search_as_far_as_needed(&mut self) {
        if self.search.reach() != self.search_reach() {
            self.search_again();
        }
    }

    pub(super) fn search_again(&mut self) {
        if self.search.was_entered() {
            self.search_for(self.search.query().to_string());
        }
    }

    pub(super) fn rebuild_shown(&mut self) {
        self.search_as_far_as_needed();
        self.tracks.songs_in_sets(self.songs_in_sets());
        self.rebuild_name_rows();
        self.ask_for_ranking();
        self.shown = if self.is_beside_a_set() {
            self.sorted_beside_set(self.songs_beside_set())
        } else {
            self.songs_in_library()
        };
    }

    /// Search hits while a search is active, otherwise the library, narrowed
    /// either way.
    fn songs_in_library(&self) -> Arc<Vec<ListedTrack>> {
        match self.search.hits() {
            Some(hits) => self.tracks.within_filter(hits),
            None if self.search.is_active() => Arc::default(),
            None => self.tracks.shown().clone(),
        }
    }

    /// The same beside a set, leaving out what does not fit it.
    fn songs_beside_set(&self) -> Arc<Vec<ListedTrack>> {
        let Some(comparison) = self.comparison() else {
            return match self.search.hits() {
                Some(hits) => self.within_set_filters(hits),
                None if self.search.is_active() => Arc::default(),
                None => self.within_set_filters(self.tracks.all()),
            };
        };
        Arc::new(match self.search.hits() {
            Some(hits) => comparison.within_search(&self.within_set_filters(hits)),
            None => {
                let set = self.set.set().expect("comparing needs a set");
                comparison.across_library(&self.within_set_filters(self.tracks.all()), set)
            }
        })
    }
}

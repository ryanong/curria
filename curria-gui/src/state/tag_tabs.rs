//! An open tag's two tabs: the songs that have it, and the songs curria
//! suggests for it. Personal tags and sound tags have the same tabs.

use curria::catalog::TrackId;
use curria::{ListedTrack, SoundSong, Suggestions};

use super::suggestion_list::{SuggestionList, SuggestionSource};
use super::tag_songs::{songs_with, suggested_for};
use super::{Area, LibraryState};
use crate::workers::{QueryCommand, RequestId};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TagTab {
    #[default]
    Songs,
    Suggestions,
}

/// Which tab shows for the tag opened last.
#[derive(Default)]
pub struct TagTabs {
    tag: Option<Area>,
    tab: TagTab,
    /// Only while Suggestions shows.
    pub(super) suggestions: Option<SuggestionList>,
}

impl LibraryState {
    // ── Reading ─────────────────────────────────────────────────────────

    pub fn tag_tab(&self) -> TagTab {
        self.tag_tabs.tab
    }

    /// The open Suggestions tab's songs, or `None` when it is not showing.
    pub(super) fn open_suggestions(&self) -> Option<&SuggestionList> {
        let suggestions = self.tag_tabs.suggestions.as_ref();
        suggestions.filter(|_| self.navigation.current().is_a_tag())
    }

    pub fn is_answering_suggestions(&self) -> bool {
        self.open_suggestions().is_some()
    }

    /// Whether the open Suggestions tab has songs to answer.
    pub fn lists_suggestions(&self) -> bool {
        self.open_suggestions()
            .is_some_and(|list| !list.songs().is_empty())
    }

    /// How many songs have the open tag.
    pub fn songs_with_open_tag(&self) -> usize {
        match self.navigation.current() {
            Area::PersonalTag(tag) => self.tracks.count_with(tag),
            Area::SoundTag(_) => self.sounds.songs_with_sound(),
            _ => 0,
        }
    }

    /// How many songs the open tag's Suggestions tab has left to answer.
    pub fn suggestions_for_open_tag(&self) -> usize {
        let listed = self.open_suggestions().filter(|list| {
            !matches!(
                list.source(),
                SuggestionSource::Guesses | SuggestionSource::FindingNearMisses(_)
            )
        });
        if let (Some(list), Some(saved)) = (listed, self.saved_answers()) {
            return list.unanswered(saved);
        }
        match self.navigation.current() {
            Area::PersonalTag(tag) => suggested_for(tag, self.tracks.with_hidden()).len(),
            Area::SoundTag(_) => self.sounds.near_misses(),
            _ => 0,
        }
    }

    /// How alike a listed song is to the open sound tag, from 0 to 1.
    pub fn likeness_to_open_sound(&self, song: TrackId) -> Option<f32> {
        if !matches!(self.navigation.current(), Area::SoundTag(_)) {
            return None;
        }
        match self.open_suggestions() {
            Some(list) => list.likeness_of(song),
            None => self.sounds.likeness_of(song),
        }
    }

    /// What the Suggestions tab says above its songs.
    pub fn suggestions_note(&self) -> &'static str {
        match self.open_suggestions().map(SuggestionList::source) {
            Some(SuggestionSource::Guesses) => "Least sure first.",
            Some(SuggestionSource::Closest) => {
                "Curria cannot guess this tag yet. These songs sound most like your Yes songs."
            }
            Some(SuggestionSource::NearMisses) if self.lists_suggestions() => {
                "These songs just miss this sound tag, most alike first. \
                 An answer changes only that song."
            }
            _ => "",
        }
    }

    /// What an open tag says when its tab lists no song.
    pub(super) fn nothing_in_open_tag(&self) -> Option<&'static str> {
        let is_sound = match self.navigation.current() {
            Area::PersonalTag(_) => false,
            Area::SoundTag(_) => true,
            _ => return None,
        };
        Some(match self.open_suggestions().map(SuggestionList::source) {
            None if is_sound && self.sounds.is_loading_songs() => "Finding its songs…",
            None if is_sound => "No songs have this sound tag yet. Open Suggestions to find some.",
            None => "No songs have this tag yet. Open Suggestions to find some.",
            Some(SuggestionSource::FindingClosest(_)) => "Finding songs like your Yes songs…",
            Some(SuggestionSource::FindingNearMisses(_)) => {
                "Finding songs that just miss this sound tag…"
            }
            Some(SuggestionSource::NothingToCompare) => {
                "Curria cannot guess this tag yet. Answer Yes to some songs first: \
                 choose one in Library and find the tag in its details."
            }
            Some(SuggestionSource::Guesses | SuggestionSource::Closest) => {
                "You have answered every song like this. Add music to get more."
            }
            Some(SuggestionSource::NearMisses) => {
                "No songs just miss this sound tag. Add music to get more."
            }
        })
    }

    /// The songs the open tag's tab lists, or `None` when no tag is open.
    pub(super) fn songs_in_open_tag(&self) -> Option<Vec<ListedTrack>> {
        if let Some(list) = self.open_suggestions() {
            return Some(list.listed(&self.tracks));
        }
        match self.navigation.current() {
            Area::PersonalTag(tag) => Some(songs_with(tag, self.tracks.all())),
            Area::SoundTag(_) => Some(self.songs_of_open_sound()),
            _ => None,
        }
    }

    /// Those switched off by hand too, so they can be switched on again.
    fn songs_of_open_sound(&self) -> Vec<ListedTrack> {
        self.sounds
            .songs()
            .into_iter()
            .filter_map(|song| self.tracks.find_unhidden(song.track_id).cloned())
            .collect()
    }

    // ── Opening ─────────────────────────────────────────────────────────

    /// Another tag opens on Songs. The same tag keeps its tab, and its
    /// suggestions are listed afresh. Renaming or deleting a tag is given up.
    pub(super) fn area_opened(&mut self) {
        self.leave_tag_alone();
        self.tag_tabs.suggestions = None;
        let area = self.navigation.current();
        if !area.is_a_tag() {
            return;
        }
        if self.tag_tabs.tag.as_ref() != Some(area) {
            self.tag_tabs.tab = TagTab::Songs;
        }
        self.tag_tabs.tag = Some(area.clone());
        self.find_suggestions();
    }

    pub fn open_tag_tab(&mut self, tab: TagTab) {
        self.tag_tabs.tab = tab;
        self.tag_tabs.suggestions = None;
        self.find_suggestions();
    }

    /// Open a personal tag with its suggestions showing.
    pub fn open_suggestions_of(&mut self, tag: String) {
        self.open_area(Area::PersonalTag(tag));
        self.open_tag_tab(TagTab::Suggestions);
    }

    pub(super) fn open_tag_renamed(&mut self, to: String) {
        let renamed = Area::PersonalTag(to);
        self.navigation.open(renamed.clone());
        self.tag_tabs.tag = Some(renamed);
    }

    /// List the open tag's suggestions if their tab shows. A sound tag's are
    /// counted on the Songs tab too, which only the library can do.
    fn find_suggestions(&mut self) {
        let is_showing = self.tag_tabs.tab == TagTab::Suggestions;
        match self.navigation.current().clone() {
            Area::PersonalTag(tag) if is_showing => {
                self.tag_tabs.suggestions = Some(self.personal_suggestions_of(tag));
            }
            Area::SoundTag(term) => {
                let request = self.find_near_misses(term);
                self.tag_tabs.suggestions =
                    is_showing.then(|| SuggestionList::finding_near_misses(request));
            }
            _ => {}
        }
    }

    fn personal_suggestions_of(&mut self, tag: String) -> SuggestionList {
        let guesses = suggested_for(&tag, self.tracks.with_hidden());
        if !guesses.is_empty() {
            return SuggestionList::of_guesses(guesses);
        }
        let request = self.take_request_id();
        self.queries.send(QueryCommand::Suggest {
            request,
            label: tag,
        });
        SuggestionList::finding_closest(request)
    }

    fn find_near_misses(&mut self, term: String) -> RequestId {
        let request = self.take_request_id();
        self.sounds.awaiting_near_misses(request);
        self.queries
            .send(QueryCommand::NearMisses { request, term });
        request
    }

    /// Count the open sound tag's suggestions again, unless they are listed,
    /// where they stay put.
    pub(super) fn recount_near_misses(&mut self) {
        if !self.is_answering_suggestions() {
            self.find_suggestions();
        }
    }

    // ── Events ──────────────────────────────────────────────────────────

    pub(super) fn closest_to_tag_found(&mut self, request: RequestId, found: Suggestions) {
        if let Some(list) = &mut self.tag_tabs.suggestions {
            let songs = found.candidates.into_iter().map(|(song, _)| song).collect();
            list.receive_closest(request, songs);
        }
    }

    pub(super) fn near_misses_found(&mut self, request: RequestId, songs: Vec<SoundSong>) {
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.receive_near_misses(request, &songs);
        }
        self.sounds.receive_near_misses(request, songs.len());
    }

    /// A sound tag's answers show once its songs are read, not the library.
    pub(super) fn suggestions_after_sound_read(&mut self) {
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.library_read();
        }
    }

    pub(super) fn suggestions_after_library_read(&mut self) {
        let Area::PersonalTag(tag) = self.navigation.current().clone() else {
            return;
        };
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.library_read();
        }
        let gives_way = self
            .open_suggestions()
            .zip(self.saved_answers())
            .is_some_and(|(list, saved)| list.gives_way_to_guesses(saved));
        if !gives_way {
            return;
        }
        let guesses = suggested_for(&tag, self.tracks.with_hidden());
        if !guesses.is_empty() {
            self.tag_tabs.suggestions = Some(SuggestionList::of_guesses(guesses));
        }
    }
}

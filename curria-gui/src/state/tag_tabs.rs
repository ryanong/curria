//! An open personal tag's two tabs: the songs that have it, and the songs
//! curria suggests for it, answered there.

use curria::Suggestions;
use curria::catalog::TrackId;

use super::suggestion_list::{SuggestionList, SuggestionSource};
use super::tag_songs::{answer_for, songs_with, suggested_for};
use super::{Answer, AnswerKey, Area, LibraryState, SongOrder};
use crate::workers::{QueryCommand, RequestId};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TagTab {
    #[default]
    Songs,
    Suggestions,
}

/// Which tab shows for the personal tag opened last.
#[derive(Default)]
pub struct TagTabs {
    tag: Option<String>,
    tab: TagTab,
    /// Only while Suggestions shows.
    suggestions: Option<SuggestionList>,
}

impl LibraryState {
    // ── Reading ─────────────────────────────────────────────────────────

    pub fn tag_tab(&self) -> TagTab {
        self.tag_tabs.tab
    }

    /// The open Suggestions tab's songs, or `None` when it is not showing.
    pub(super) fn open_suggestions(&self) -> Option<&SuggestionList> {
        self.open_personal_tag()?;
        self.tag_tabs.suggestions.as_ref()
    }

    pub fn is_answering_suggestions(&self) -> bool {
        self.open_suggestions().is_some()
    }

    /// How many songs the open tag's Songs tab lists.
    pub fn songs_with_open_tag(&self) -> usize {
        self.open_personal_tag()
            .map_or(0, |tag| self.tracks.count_with(tag))
    }

    /// How many songs the open tag's Suggestions tab has left to answer.
    pub fn suggestions_for_open_tag(&self) -> usize {
        let Some(tag) = self.open_personal_tag() else {
            return 0;
        };
        match self.open_suggestions() {
            Some(list) if list.source() != SuggestionSource::Guesses => {
                list.unanswered(&self.tracks)
            }
            _ => suggested_for(tag, self.tracks.all()).len(),
        }
    }

    /// The answer a listed song stands at for the open tag.
    pub fn answer_in_open_tag(&self, song: TrackId) -> Option<Answer> {
        match self.open_suggestions() {
            Some(list) => list.answer_of(song, &self.tracks),
            None => answer_for(self.tracks.find(song)?, self.open_personal_tag()?),
        }
    }

    /// What the Suggestions tab says above its songs.
    pub fn suggestions_note(&self) -> &'static str {
        match self.open_suggestions().map(SuggestionList::source) {
            Some(SuggestionSource::Guesses) => {
                "Least sure first. Press 1 for Yes, 2 for Partly, 3 for No, Z to clear."
            }
            Some(SuggestionSource::Closest) => {
                "Curria cannot guess this tag yet. These songs sound most like your Yes songs."
            }
            _ => "",
        }
    }

    /// What an open tag says when its tab lists no song.
    pub(super) fn nothing_in_open_tag(&self) -> Option<&'static str> {
        self.open_personal_tag()?;
        Some(match self.open_suggestions().map(SuggestionList::source) {
            None => "No songs have this tag yet. Open Suggestions to find some.",
            Some(SuggestionSource::FindingClosest(_)) => "Finding songs like your Yes songs…",
            Some(SuggestionSource::NothingToCompare) => {
                "Curria cannot guess this tag yet. Answer Yes to some songs first: \
                 choose one in Library and find the tag in its details."
            }
            Some(SuggestionSource::Guesses | SuggestionSource::Closest) => {
                "You have answered every song like this. Add music to get more."
            }
        })
    }

    pub(super) fn songs_in_open_tag(&self, tag: &str) -> Vec<curria::ListedTrack> {
        match self.open_suggestions() {
            Some(list) => list.listed(&self.tracks),
            None => songs_with(tag, self.tracks.all()),
        }
    }

    fn open_personal_tag(&self) -> Option<&str> {
        match self.navigation.current() {
            Area::PersonalTag(tag) => Some(tag),
            _ => None,
        }
    }

    // ── Opening ─────────────────────────────────────────────────────────

    /// Another tag opens on Songs. The same tag keeps its tab, and its
    /// suggestions are listed afresh. Renaming or deleting a tag is given up.
    pub(super) fn area_opened(&mut self) {
        self.leave_tag_alone();
        self.tag_tabs.suggestions = None;
        let Some(tag) = self.open_personal_tag().map(str::to_string) else {
            return;
        };
        let is_another = self.tag_tabs.tag.as_ref() != Some(&tag);
        self.tag_tabs.tag = Some(tag);
        if is_another {
            self.tag_tabs.tab = TagTab::Songs;
        }
        self.list_suggestions_if_showing();
    }

    pub fn open_tag_tab(&mut self, tab: TagTab) {
        self.tag_tabs.tab = tab;
        self.tag_tabs.suggestions = None;
        self.list_suggestions_if_showing();
    }

    /// Open a personal tag with its suggestions showing.
    pub fn open_suggestions_of(&mut self, tag: String) {
        self.open_area(Area::PersonalTag(tag));
        self.open_tag_tab(TagTab::Suggestions);
    }

    pub(super) fn open_tag_renamed(&mut self, to: String) {
        self.navigation.open(Area::PersonalTag(to.clone()));
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.rename_tag(to.clone());
        }
        self.tag_tabs.tag = Some(to);
    }

    fn list_suggestions_if_showing(&mut self) {
        let Some(tag) = self.open_personal_tag().map(str::to_string) else {
            return;
        };
        if self.tag_tabs.tab != TagTab::Suggestions {
            return;
        }
        let guesses = suggested_for(&tag, self.tracks.all());
        self.tag_tabs.suggestions = Some(if guesses.is_empty() {
            self.find_closest_to(tag)
        } else {
            SuggestionList::of_guesses(tag, guesses)
        });
    }

    fn find_closest_to(&mut self, tag: String) -> SuggestionList {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::Suggest {
            request,
            label: tag.clone(),
        });
        SuggestionList::finding_closest(tag, request)
    }

    // ── Answering ───────────────────────────────────────────────────────

    /// Answer a song on the Suggestions tab. What is selected and what plays
    /// stay as they are.
    pub fn answer_suggested(&mut self, song: TrackId, answer: Answer) {
        let Some(list) = self.open_suggestions().filter(|list| list.contains(song)) else {
            return;
        };
        if list.answer_of(song, &self.tracks) == Some(answer) {
            return;
        }
        let Some(path) = self
            .tracks
            .find(song)
            .map(|listed| listed.track.path().to_string())
        else {
            return;
        };
        self.withdraw_suggested_answer(song);
        let tag = self.open_personal_tag().unwrap_or_default().to_string();
        let request = self.send_label(path, tag, Some(answer.fit()));
        self.show_unsettled(song, Some(answer), request);
    }

    /// Keys 1, 2 and 3 answer the selected song and go on to the next one
    /// without an answer; Z takes the answer back.
    pub fn press_answer_key(&mut self, key: AnswerKey) {
        let Some(song) = self.selected_suggestion() else {
            return;
        };
        match key {
            AnswerKey::Answer(answer) => {
                self.answer_suggested(song, answer);
                self.go_to_next_unanswered(song);
            }
            AnswerKey::Clear => self.withdraw_suggested_answer(song),
        }
    }

    fn selected_suggestion(&self) -> Option<TrackId> {
        let selected = self.navigation.selected()?;
        self.open_suggestions()?
            .contains(selected)
            .then_some(selected)
    }

    fn go_to_next_unanswered(&mut self, song: TrackId) {
        let Some(list) = self.open_suggestions() else {
            return;
        };
        let Some(next) = list.next_unanswered(song, &self.tracks) else {
            return;
        };
        let order = list.songs().clone();
        self.select_song(next);
        self.play_past_intro_of(next, order);
    }

    fn play_past_intro_of(&mut self, song: TrackId, list: SongOrder) {
        if let Some(listed) = self.tracks.find(song) {
            self.play_past_intro(listed.track.source.clone(), list);
        }
    }

    /// Put the song's rating back as it was before it was answered here.
    /// Changing an answer does this too: withdrawing only reaches one rating
    /// back.
    fn withdraw_suggested_answer(&mut self, song: TrackId) {
        if self.answer_in_open_tag(song).is_none() {
            return;
        }
        let label = self.open_personal_tag().unwrap_or_default().to_string();
        let request = self.take_request_id();
        self.queries.send(QueryCommand::UndoRating {
            request,
            track: song,
            label,
        });
        self.show_unsettled(song, None, request);
    }

    fn show_unsettled(&mut self, song: TrackId, answer: Option<Answer>, request: RequestId) {
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.answering(song, answer, request);
        }
    }

    /// Whether `song` is on the open Suggestions tab of `tag`.
    pub(super) fn suggests(&self, tag: &str, song: TrackId) -> bool {
        self.open_personal_tag() == Some(tag)
            && self
                .open_suggestions()
                .is_some_and(|list| list.contains(song))
    }

    // ── Events ──────────────────────────────────────────────────────────

    pub(super) fn closest_to_tag_found(&mut self, request: RequestId, found: Suggestions) {
        if let Some(list) = &mut self.tag_tabs.suggestions {
            let songs = found.candidates.into_iter().map(|(song, _)| song).collect();
            list.receive_closest(request, songs);
        }
    }

    pub(super) fn suggested_answer_saved(&mut self, request: RequestId) {
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.saved(request);
        }
    }

    /// Returns whether the failure is one the tab explains by itself.
    pub(super) fn suggestions_failed(&mut self, request: RequestId) -> bool {
        let Some(list) = &mut self.tag_tabs.suggestions else {
            return false;
        };
        list.not_saved(request);
        list.nothing_to_compare(request)
    }

    pub(super) fn suggestions_after_library_read(&mut self) {
        let Some(list) = &mut self.tag_tabs.suggestions else {
            return;
        };
        list.library_read();
        if !list.gives_way_to_guesses(&self.tracks) {
            return;
        }
        let Some(tag) = self.open_personal_tag().map(str::to_string) else {
            return;
        };
        let guesses = suggested_for(&tag, self.tracks.all());
        if !guesses.is_empty() {
            self.tag_tabs.suggestions = Some(SuggestionList::of_guesses(tag, guesses));
        }
    }
}

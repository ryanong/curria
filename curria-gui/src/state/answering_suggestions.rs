//! Answering the songs on a tag's Suggestions tab, by key or click, and
//! taking answers back. A personal tag's answer is a rating; a sound tag's is
//! a switch.

use curria::catalog::TrackId;

use super::suggestion_list::{AnsweredTag, SavedAnswers, SuggestionList};
use super::{Answer, AnswerKey, Area, LibraryState, SongOrder};
use crate::workers::{QueryCommand, RequestId, SoundChange};

impl LibraryState {
    // ── Reading ─────────────────────────────────────────────────────────

    /// The answers a song can be given for the open tag. A song has a sound
    /// tag or not, never partly.
    pub fn answers_offered(&self) -> &'static [Answer] {
        match self.navigation.current() {
            Area::SoundTag(_) => &[Answer::Yes, Answer::No],
            _ => &[Answer::Yes, Answer::Partly, Answer::No],
        }
    }

    /// The answer a listed song stands at for the open tag.
    pub fn answer_in_open_tag(&self, song: TrackId) -> Option<Answer> {
        let saved = self.saved_answers()?;
        match self.open_suggestions() {
            Some(list) => list.answer_of(song, saved),
            None => saved.of(song),
        }
    }

    pub fn can_undo_answer(&self) -> bool {
        self.open_suggestions()
            .is_some_and(SuggestionList::can_undo)
    }

    pub(super) fn saved_answers(&self) -> Option<SavedAnswers<'_>> {
        let tag = match self.navigation.current() {
            Area::PersonalTag(tag) => AnsweredTag::Personal(tag),
            Area::SoundTag(_) => AnsweredTag::Sound(&self.sounds),
            _ => return None,
        };
        Some(SavedAnswers {
            tracks: &self.tracks,
            tag,
        })
    }

    /// Whether `song` is on the open Suggestions tab of `area`'s tag.
    pub(super) fn suggests(&self, area: &Area, song: TrackId) -> bool {
        self.navigation.is_open(area)
            && self
                .open_suggestions()
                .is_some_and(|list| list.contains(song))
    }

    // ── Keys ────────────────────────────────────────────────────────────

    /// An answer or a skip goes on to the next song without an answer. Undo
    /// works wherever the selection is; the other keys need a selected song.
    pub fn press_answer_key(&mut self, key: AnswerKey) {
        if key == AnswerKey::Undo {
            return self.undo_answer();
        }
        let Some(song) = self.selected_suggestion() else {
            return;
        };
        match key {
            AnswerKey::Answer(answer) if self.answers_offered().contains(&answer) => {
                self.answer_suggested(song, answer);
                self.go_to_next_unanswered(song);
            }
            AnswerKey::Skip => self.go_to_next_unanswered(song),
            AnswerKey::Clear => self.change_answer(song, None),
            AnswerKey::Answer(_) | AnswerKey::Undo => {}
        }
    }

    fn selected_suggestion(&self) -> Option<TrackId> {
        let selected = self.navigation.selected()?;
        self.open_suggestions()?
            .contains(selected)
            .then_some(selected)
    }

    fn go_to_next_unanswered(&mut self, song: TrackId) {
        let (Some(list), Some(saved)) = (self.open_suggestions(), self.saved_answers()) else {
            return;
        };
        let Some(next) = list.next_unanswered(song, saved) else {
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

    // ── Changing answers ────────────────────────────────────────────────

    /// Answer a song on the Suggestions tab. What is selected and what plays
    /// stay as they are.
    pub fn answer_suggested(&mut self, song: TrackId, answer: Answer) {
        self.change_answer(song, Some(answer));
    }

    /// Put the song changed latest back as it was, and select it. What plays
    /// stays as it is.
    pub fn undo_answer(&mut self) {
        let Some(list) = &mut self.tag_tabs.suggestions else {
            return;
        };
        let Some((song, answer_before)) = list.take_latest_change() else {
            return;
        };
        self.save_answer(song, answer_before);
        self.select_song(song);
    }

    /// Give a listed song an answer, or none, so that Undo can take it back.
    fn change_answer(&mut self, song: TrackId, answer: Option<Answer>) {
        let is_listed = self
            .open_suggestions()
            .is_some_and(|list| list.contains(song));
        let before = self.answer_in_open_tag(song);
        if !is_listed || before == answer {
            return;
        }
        let Some(request) = self.save_answer(song, answer) else {
            return;
        };
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.remember_change(song, before, request);
        }
    }

    /// Returns the request that saves it, or `None` when there is nothing to
    /// save.
    fn save_answer(&mut self, song: TrackId, answer: Option<Answer>) -> Option<RequestId> {
        let request = match self.navigation.current().clone() {
            Area::PersonalTag(tag) => self.save_rating(song, tag, answer),
            Area::SoundTag(term) => Some(self.save_switch(song, term, answer)),
            _ => None,
        }?;
        if let Some(list) = &mut self.tag_tabs.suggestions {
            list.answering(song, answer, request);
        }
        Some(request)
    }

    /// A changed rating is withdrawn first: withdrawing only reaches one
    /// rating back.
    fn save_rating(
        &mut self,
        song: TrackId,
        tag: String,
        answer: Option<Answer>,
    ) -> Option<RequestId> {
        let path = self.tracks.find(song)?.track.path().to_string();
        let withdrawn = self
            .answer_in_open_tag(song)
            .map(|_| self.withdraw_rating(song, tag.clone()));
        match answer {
            Some(answer) => Some(self.send_label(path, tag, Some(answer.fit()))),
            None => withdrawn,
        }
    }

    fn withdraw_rating(&mut self, song: TrackId, tag: String) -> RequestId {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::UndoRating {
            request,
            track: song,
            label: tag,
        });
        request
    }

    /// Without an answer the song follows its likeness again.
    fn save_switch(&mut self, track: TrackId, term: String, answer: Option<Answer>) -> RequestId {
        let change = match answer {
            Some(answer) => SoundChange::Switch {
                term,
                track,
                is_on: answer == Answer::Yes,
            },
            None => SoundChange::ClearSwitch { term, track },
        };
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::ChangeSound { request, change });
        request
    }

    // ── Events ──────────────────────────────────────────────────────────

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
}

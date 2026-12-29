//! The songs on a tag's Suggestions tab. They are fixed when the tab opens,
//! so nothing moves under the user's hands while they answer.

use std::collections::HashMap;

use curria::catalog::TrackId;
use curria::{ListedTrack, SoundSong};

use super::tag_songs::answer_for;
use super::{Answer, SongOrder, Sounds, TrackList};
use crate::workers::RequestId;

/// Where the listed songs come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuggestionSource {
    /// The model's guesses, least sure first.
    Guesses,
    /// There are no guesses; asking for the songs closest to the Yes songs.
    FindingClosest(RequestId),
    /// The songs closest to the Yes songs, closest first.
    Closest,
    /// The tag has no Yes songs curria has listened to.
    NothingToCompare,
    /// Asking for the songs that just miss a sound tag.
    FindingNearMisses(RequestId),
    /// The songs that just miss a sound tag, most alike first.
    NearMisses,
}

/// The answers the library has for the open tag.
#[derive(Clone, Copy)]
pub struct SavedAnswers<'a> {
    pub tracks: &'a TrackList,
    pub tag: AnsweredTag<'a>,
}

#[derive(Clone, Copy)]
pub enum AnsweredTag<'a> {
    Personal(&'a str),
    /// The sound tag open in these.
    Sound(&'a Sounds),
}

impl SavedAnswers<'_> {
    pub fn of(&self, song: TrackId) -> Option<Answer> {
        match self.tag {
            AnsweredTag::Personal(tag) => answer_for(self.tracks.find(song)?, tag),
            AnsweredTag::Sound(sounds) => sounds.switch_of(song).map(Answer::of_switch),
        }
    }
}

/// An answer given here that the library's list does not show yet. `None`
/// takes the answer back.
struct Unsettled {
    answer: Option<Answer>,
    request: RequestId,
    saved: bool,
}

/// An answer given or cleared here, which Undo takes back.
struct Change {
    song: TrackId,
    answer_before: Option<Answer>,
    request: RequestId,
}

pub struct SuggestionList {
    source: SuggestionSource,
    songs: SongOrder,
    /// How alike the songs that just miss a sound tag are to it.
    likenesses: HashMap<TrackId, f32>,
    unsettled: HashMap<TrackId, Unsettled>,
    /// Oldest first.
    changes: Vec<Change>,
}

impl SuggestionList {
    fn new(source: SuggestionSource, songs: Vec<TrackId>) -> Self {
        Self {
            source,
            songs: songs.into(),
            likenesses: HashMap::new(),
            unsettled: HashMap::new(),
            changes: Vec::new(),
        }
    }

    pub fn of_guesses(songs: Vec<TrackId>) -> Self {
        Self::new(SuggestionSource::Guesses, songs)
    }

    pub fn finding_closest(request: RequestId) -> Self {
        Self::new(SuggestionSource::FindingClosest(request), Vec::new())
    }

    pub fn finding_near_misses(request: RequestId) -> Self {
        Self::new(SuggestionSource::FindingNearMisses(request), Vec::new())
    }

    pub fn source(&self) -> SuggestionSource {
        self.source
    }

    pub fn songs(&self) -> &SongOrder {
        &self.songs
    }

    pub fn contains(&self, song: TrackId) -> bool {
        self.songs.contains(&song)
    }

    pub fn likeness_of(&self, song: TrackId) -> Option<f32> {
        self.likenesses.get(&song).copied()
    }

    /// The listed songs still in the library and not hidden since.
    pub fn listed(&self, tracks: &TrackList) -> Vec<ListedTrack> {
        self.songs
            .iter()
            .filter_map(|&song| tracks.find_unhidden(song).cloned())
            .collect()
    }

    pub fn answer_of(&self, song: TrackId, saved: SavedAnswers) -> Option<Answer> {
        match self.unsettled.get(&song) {
            Some(given) => given.answer,
            None => saved.of(song),
        }
    }

    pub fn unanswered(&self, saved: SavedAnswers) -> usize {
        self.songs
            .iter()
            .filter(|&&song| self.is_unanswered(song, saved))
            .count()
    }

    /// The first song below `song` that is still to be answered.
    pub fn next_unanswered(&self, song: TrackId, saved: SavedAnswers) -> Option<TrackId> {
        self.songs
            .iter()
            .copied()
            .skip_while(|&listed| listed != song)
            .skip(1)
            .find(|&listed| self.is_unanswered(listed, saved))
    }

    /// The tag has had no guesses since the tab opened, and no song here is
    /// answered or can be by Undo, so guesses that arrive can take the list's
    /// place.
    pub fn gives_way_to_guesses(&self, saved: SavedAnswers) -> bool {
        self.source != SuggestionSource::Guesses
            && self.changes.is_empty()
            && self
                .songs
                .iter()
                .all(|&song| self.answer_of(song, saved).is_none())
    }

    // ── Songs on their way ──────────────────────────────────────────────

    pub fn receive_closest(&mut self, request: RequestId, songs: Vec<TrackId>) {
        if self.source == SuggestionSource::FindingClosest(request) {
            self.source = SuggestionSource::Closest;
            self.songs = songs.into();
        }
    }

    pub fn receive_near_misses(&mut self, request: RequestId, songs: &[SoundSong]) {
        if self.source == SuggestionSource::FindingNearMisses(request) {
            self.source = SuggestionSource::NearMisses;
            self.songs = songs.iter().map(|song| song.track_id).collect();
            self.likenesses = songs
                .iter()
                .map(|song| (song.track_id, song.likeness))
                .collect();
        }
    }

    /// Returns whether `request` was looking for the closest songs.
    pub fn nothing_to_compare(&mut self, request: RequestId) -> bool {
        let was_finding = self.source == SuggestionSource::FindingClosest(request);
        if was_finding {
            self.source = SuggestionSource::NothingToCompare;
        }
        was_finding
    }

    // ── Answers on their way to the library ─────────────────────────────

    /// Show `answer` for `song` while `request` saves it.
    pub fn answering(&mut self, song: TrackId, answer: Option<Answer>, request: RequestId) {
        let given = Unsettled {
            answer,
            request,
            saved: false,
        };
        self.unsettled.insert(song, given);
    }

    pub fn saved(&mut self, request: RequestId) {
        for given in self.unsettled.values_mut() {
            given.saved |= given.request == request;
        }
    }

    /// The library kept what it had, so there is nothing to undo.
    pub fn not_saved(&mut self, request: RequestId) {
        self.unsettled.retain(|_, given| given.request != request);
        self.changes.retain(|change| change.request != request);
    }

    /// The library was read again, so what was saved before shows in it.
    pub fn library_read(&mut self) {
        self.unsettled.retain(|_, given| !given.saved);
    }

    // ── Undo ────────────────────────────────────────────────────────────

    /// Let Undo put `song` back at `answer_before`, unless `request` fails.
    pub fn remember_change(
        &mut self,
        song: TrackId,
        answer_before: Option<Answer>,
        request: RequestId,
    ) {
        self.changes.push(Change {
            song,
            answer_before,
            request,
        });
    }

    pub fn can_undo(&self) -> bool {
        !self.changes.is_empty()
    }

    /// The song changed latest and the answer it had before, forgotten here.
    pub fn take_latest_change(&mut self) -> Option<(TrackId, Option<Answer>)> {
        let change = self.changes.pop()?;
        Some((change.song, change.answer_before))
    }

    fn is_unanswered(&self, song: TrackId, saved: SavedAnswers) -> bool {
        saved.tracks.find_unhidden(song).is_some() && self.answer_of(song, saved).is_none()
    }
}

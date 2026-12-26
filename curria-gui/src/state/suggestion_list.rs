//! The songs on a tag's Suggestions tab. They are fixed when the tab opens,
//! so nothing moves under the user's hands while they answer.

use std::collections::HashMap;

use curria::ListedTrack;
use curria::catalog::TrackId;

use super::tag_songs::answer_for;
use super::{Answer, SongOrder, TrackList};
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
}

/// An answer given here that the library's list does not show yet. `None`
/// takes the answer back.
struct Unsettled {
    answer: Option<Answer>,
    request: RequestId,
    saved: bool,
}

pub struct SuggestionList {
    tag: String,
    source: SuggestionSource,
    songs: SongOrder,
    unsettled: HashMap<TrackId, Unsettled>,
}

impl SuggestionList {
    pub fn of_guesses(tag: String, songs: Vec<TrackId>) -> Self {
        Self {
            tag,
            source: SuggestionSource::Guesses,
            songs: songs.into(),
            unsettled: HashMap::new(),
        }
    }

    pub fn finding_closest(tag: String, request: RequestId) -> Self {
        Self {
            source: SuggestionSource::FindingClosest(request),
            ..Self::of_guesses(tag, Vec::new())
        }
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

    /// The listed songs still in the library.
    pub fn listed(&self, tracks: &TrackList) -> Vec<ListedTrack> {
        self.songs
            .iter()
            .filter_map(|&song| tracks.find(song).cloned())
            .collect()
    }

    pub fn answer_of(&self, song: TrackId, tracks: &TrackList) -> Option<Answer> {
        match self.unsettled.get(&song) {
            Some(given) => given.answer,
            None => answer_for(tracks.find(song)?, &self.tag),
        }
    }

    pub fn unanswered(&self, tracks: &TrackList) -> usize {
        self.songs
            .iter()
            .filter(|&&song| self.is_unanswered(song, tracks))
            .count()
    }

    /// The first song below `song` that is still to be answered.
    pub fn next_unanswered(&self, song: TrackId, tracks: &TrackList) -> Option<TrackId> {
        self.songs
            .iter()
            .copied()
            .skip_while(|&listed| listed != song)
            .skip(1)
            .find(|&listed| self.is_unanswered(listed, tracks))
    }

    /// The tag has had no guesses since the tab opened, and no song here is
    /// answered, so guesses that arrive can take the list's place.
    pub fn gives_way_to_guesses(&self, tracks: &TrackList) -> bool {
        self.source != SuggestionSource::Guesses
            && self
                .songs
                .iter()
                .all(|&song| self.answer_of(song, tracks).is_none())
    }

    pub fn rename_tag(&mut self, to: String) {
        self.tag = to;
    }

    // ── The closest songs ───────────────────────────────────────────────

    pub fn is_finding(&self, request: RequestId) -> bool {
        self.source == SuggestionSource::FindingClosest(request)
    }

    pub fn receive_closest(&mut self, request: RequestId, songs: Vec<TrackId>) {
        if self.is_finding(request) {
            self.source = SuggestionSource::Closest;
            self.songs = songs.into();
        }
    }

    /// Returns whether `request` was looking for the closest songs.
    pub fn nothing_to_compare(&mut self, request: RequestId) -> bool {
        let was_finding = self.is_finding(request);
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

    /// The library kept what it had.
    pub fn not_saved(&mut self, request: RequestId) {
        self.unsettled.retain(|_, given| given.request != request);
    }

    /// The library was read again, so what was saved before shows in it.
    pub fn library_read(&mut self) {
        self.unsettled.retain(|_, given| !given.saved);
    }

    fn is_unanswered(&self, song: TrackId, tracks: &TrackList) -> bool {
        tracks.find(song).is_some() && self.answer_of(song, tracks).is_none()
    }
}

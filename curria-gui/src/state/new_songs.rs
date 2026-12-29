use std::collections::HashMap;

use curria::ListedTrack;
use curria::catalog::{Example, Fit, TrackId};

use super::reviewed_song::{Standing, summarize_answers};
use super::{Answer, ReviewedSong, SongOrder, TrackList, tag_to_add};
use crate::workers::RequestId;

/// The songs that had no rating when the app started or were added since,
/// newest first. The list never changes order, and a song stays in it once
/// rated, so nothing moves under the user's hands.
#[derive(Default)]
pub struct NewSongs {
    request: Option<RequestId>,
    listed_once: bool,
    songs: Vec<ReviewedSong>,
    open: Option<TrackId>,
    confirmations: Vec<Confirmation>,
    undoing: Option<RequestId>,
    /// Created here. The library knows a tag only once a song is confirmed with it.
    created_tags: Vec<String>,
}

/// Ratings saved together, with what it takes to undo them.
pub struct Confirmation {
    request: RequestId,
    song: TrackId,
    was_open: bool,
    standing_before: Standing,
    ratings: Vec<(String, Fit)>,
}

impl Confirmation {
    /// What was saved, whatever the user has changed since.
    pub fn summary(&self) -> String {
        summarize_answers(&self.tags(), |tag| self.answer_for(tag))
    }

    fn answer_for(&self, tag: &str) -> Answer {
        let saved = self.ratings.iter().find(|(name, _)| name == tag);
        saved.map_or(Answer::No, |(_, fit)| match fit.role() {
            Example::Positive => Answer::Yes,
            Example::Partly => Answer::Partly,
            Example::Negative => Answer::No,
        })
    }

    pub fn tags(&self) -> Vec<String> {
        self.ratings.iter().map(|(tag, _)| tag.clone()).collect()
    }
}

/// What confirming a song asks of the library.
pub struct ToSave {
    /// Tags to take the song's previous confirmation back from first, as
    /// undoing only reaches one rating back.
    pub withdrawn: Vec<String>,
    pub ratings: Vec<(String, Fit)>,
}

impl NewSongs {
    // ── Reading ─────────────────────────────────────────────────────────

    pub fn is_loading(&self) -> bool {
        !self.listed_once
    }

    /// How many songs have no rating yet, skipped ones too.
    pub fn waiting(&self) -> usize {
        self.songs.iter().filter(|song| song.is_unrated()).count()
    }

    /// `3 of 12 confirmed`.
    pub fn progress(&self) -> String {
        let confirmed = self.songs.iter().filter(|song| !song.is_unrated()).count();
        format!("{confirmed} of {} confirmed", self.songs.len())
    }

    /// Songs neither confirmed nor skipped, in list order.
    pub(super) fn waiting_ids(&self) -> Vec<TrackId> {
        self.songs
            .iter()
            .filter(|song| song.standing == Standing::Waiting)
            .map(ReviewedSong::id)
            .collect()
    }

    pub fn songs(&self) -> &[ReviewedSong] {
        &self.songs
    }

    pub fn order(&self) -> SongOrder {
        self.songs.iter().map(ReviewedSong::id).collect()
    }

    pub fn open(&self) -> Option<&ReviewedSong> {
        self.song(self.open?)
    }

    /// Where the open song is in the list.
    pub fn open_place(&self) -> Option<usize> {
        self.place_of(self.open?)
    }

    /// The song confirmed last, with what was saved for it.
    pub fn last_confirmed(&self) -> Option<(&ReviewedSong, &Confirmation)> {
        let last = self.confirmations.last()?;
        Some((self.song(last.song)?, last))
    }

    /// The library's tags, then those created here that it does not know yet.
    pub fn tags(&self, known: &[String]) -> Vec<String> {
        let unknown = self.created_tags.iter().filter(|tag| !known.contains(tag));
        known.iter().chain(unknown).cloned().collect()
    }

    // ── The list from the library ───────────────────────────────────────

    pub(super) fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    /// Take the latest unrated songs. While `reviewing`, the open song's
    /// answers stay exactly as they are.
    pub(super) fn receive(
        &mut self,
        request: RequestId,
        unrated: Vec<ListedTrack>,
        library: &TrackList,
        reviewing: bool,
    ) {
        if self.request != Some(request) {
            return;
        }
        self.listed_once = true;
        let frozen = self.open.filter(|_| reviewing);
        let mut unrated: HashMap<_, _> = unrated
            .into_iter()
            .map(|listed| (listed.track.id(), listed))
            .collect();
        self.songs.retain_mut(|song| {
            let still_unrated = unrated.remove(&song.id());
            if still_unrated.is_some() && !song.is_unrated() {
                song.standing = Standing::Waiting;
            } else if still_unrated.is_none() && song.is_unrated() {
                song.standing = Standing::RatedElsewhere;
            }
            let Some(latest) = still_unrated.or_else(|| library.find_unhidden(song.id()).cloned())
            else {
                return false;
            };
            song.take_tempo(&latest);
            if song.standing != Standing::Confirmed && frozen != Some(song.id()) {
                song.refresh(latest);
            }
            true
        });
        self.songs
            .extend(unrated.into_values().map(ReviewedSong::new));
        self.songs
            .sort_by_key(|song| std::cmp::Reverse(song.id().0));
        self.confirmations.retain(|confirmation| {
            self.songs
                .iter()
                .any(|song| song.id() == confirmation.song && song.standing == Standing::Confirmed)
        });
        self.open_a_waiting_song_unless(reviewing);
    }

    /// A song the user is looking at stays open, whatever became of it.
    fn open_a_waiting_song_unless(&mut self, reviewing: bool) {
        let stays = self
            .open()
            .is_some_and(|song| reviewing || song.is_unrated());
        if !stays {
            self.open_next_waiting();
        }
    }

    /// A list asked for before a change would undo it on screen.
    fn drop_list_on_its_way(&mut self) {
        self.request = None;
    }

    // ── Moving through the list ─────────────────────────────────────────

    pub(super) fn open_song(&mut self, id: TrackId) {
        if self.song(id).is_some() {
            self.open = Some(id);
        }
    }

    /// Open the next song that needs an answer: those further on first, then
    /// those left behind. With none left, nothing is open.
    pub(super) fn open_next_waiting(&mut self) {
        let here = self.open_place().map_or(0, |place| place + 1);
        let (before, after) = self.songs.split_at(here);
        self.open = after
            .iter()
            .chain(before)
            .find(|song| song.standing() == Standing::Waiting)
            .map(ReviewedSong::id);
    }

    /// Go on without rating the open song. It does not come up again by itself.
    pub(super) fn skip(&mut self) {
        if let Some(song) = self.open_mut().filter(|song| song.is_unrated()) {
            song.standing = Standing::Skipped;
        }
        self.open_next_waiting();
    }

    /// The song above in the list. Once none is open, that is the last one.
    pub(super) fn go_to_previous(&mut self) {
        let here = self.open_place().unwrap_or(self.songs.len());
        if let Some(song) = self.songs[..here].last() {
            self.open = Some(song.id());
        }
    }

    pub(super) fn go_to_next(&mut self) {
        let below = self.open_place().and_then(|here| self.songs.get(here + 1));
        if let Some(song) = below {
            self.open = Some(song.id());
        }
    }

    // ── Changing the open song ──────────────────────────────────────────

    pub(super) fn step_tag(&mut self, tag: &str) {
        if let Some(song) = self.open_mut() {
            song.step(tag);
        }
    }

    /// Make a tag, new or existing, a yes on the open song.
    pub(super) fn create_tag(&mut self, known: &[String], typed: &str) {
        let tags = self.tags(known);
        let Some(tag) = tag_to_add(&tags, &[], typed) else {
            return;
        };
        let Some(song) = self.open_mut() else {
            return;
        };
        song.answer(&tag, Answer::Yes);
        if !tags.contains(&tag) {
            self.created_tags.push(tag);
        }
    }

    // ── Confirming ──────────────────────────────────────────────────────

    /// Count a song's answers as the user's, to be saved by `request`.
    pub(super) fn confirm(
        &mut self,
        id: TrackId,
        known: &[String],
        request: RequestId,
    ) -> Option<ToSave> {
        let tags = self.tags(known);
        let was_open = self.open == Some(id);
        let song = self.songs.iter_mut().find(|song| song.id() == id)?;
        let is_allowed = was_open || song.can_be_confirmed_from_the_list();
        if tags.is_empty() || !is_allowed || song.is_settled() {
            return None;
        }
        let ratings = song.ratings(&tags);
        let standing = std::mem::replace(&mut song.standing, Standing::Confirmed);
        song.changed = false;
        let previous = self.take_confirmation(|confirmation| confirmation.song == id);
        self.confirmations.push(Confirmation {
            request,
            song: id,
            was_open,
            standing_before: previous
                .as_ref()
                .map_or(standing, |previous| previous.standing_before),
            ratings: ratings.clone(),
        });
        self.drop_list_on_its_way();
        Some(ToSave {
            withdrawn: previous.map_or_else(Vec::new, |previous| previous.tags()),
            ratings,
        })
    }

    /// Take the last confirmation back, its ratings to be withdrawn by `request`.
    pub(super) fn undo(&mut self, request: RequestId) -> Option<(TrackId, Vec<String>)> {
        let confirmation = self.confirmations.pop()?;
        Some(self.withdraw(confirmation, request))
    }

    /// Take the open song's confirmation back, however long ago it was.
    pub(super) fn clear(&mut self, request: RequestId) -> Option<(TrackId, Vec<String>)> {
        let open = self.open?;
        let confirmation = self.take_confirmation(|confirmation| confirmation.song == open)?;
        Some(self.withdraw(confirmation, request))
    }

    fn withdraw(
        &mut self,
        confirmation: Confirmation,
        request: RequestId,
    ) -> (TrackId, Vec<String>) {
        self.drop_list_on_its_way();
        self.undoing = Some(request);
        self.take_back(&confirmation);
        (confirmation.song, confirmation.tags())
    }

    /// Returns whether `request` was saving or undoing a confirmation. A song
    /// that could not be saved needs an answer again.
    pub(super) fn failed(&mut self, request: RequestId) -> bool {
        let unsaved = self.take_confirmation(|confirmation| confirmation.request == request);
        if let Some(confirmation) = &unsaved {
            self.take_back(confirmation);
        }
        unsaved.is_some() || self.undoing == Some(request)
    }

    /// Undoing would now withdraw a later rating instead of the confirmation.
    pub(super) fn rated_elsewhere(&mut self, id: TrackId) {
        self.take_confirmation(|confirmation| confirmation.song == id);
        if let Some(song) = self.songs.iter_mut().find(|song| song.id() == id) {
            song.standing = Standing::RatedElsewhere;
            song.changed = false;
        }
    }

    /// The song keeps the answers it was confirmed with, for the user to change.
    fn take_back(&mut self, confirmation: &Confirmation) {
        let id = confirmation.song;
        if let Some(song) = self.songs.iter_mut().find(|song| song.id() == id) {
            song.standing = confirmation.standing_before;
            song.changed = true;
        }
        if confirmation.was_open {
            self.open = Some(id);
        }
    }

    fn take_confirmation(
        &mut self,
        wanted: impl Fn(&Confirmation) -> bool,
    ) -> Option<Confirmation> {
        let nth = self.confirmations.iter().position(wanted)?;
        Some(self.confirmations.remove(nth))
    }

    fn open_mut(&mut self) -> Option<&mut ReviewedSong> {
        let open = self.open?;
        self.songs.iter_mut().find(|song| song.id() == open)
    }

    fn song(&self, id: TrackId) -> Option<&ReviewedSong> {
        self.songs.iter().find(|song| song.id() == id)
    }

    fn place_of(&self, id: TrackId) -> Option<usize> {
        self.songs.iter().position(|song| song.id() == id)
    }
}

#[cfg(test)]
#[path = "new_songs_tests.rs"]
mod tests;

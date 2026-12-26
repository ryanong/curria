//! Rating the songs that have no rating yet: what confirming saves, and which
//! song plays.

use curria::catalog::TrackId;

use super::new_songs::ToSave;
use super::{Area, LibraryState, NewSongs, ReviewAction, ReviewedSong};
use crate::workers::{PlaybackCommand, QueryCommand, RequestId};

impl LibraryState {
    pub fn new_songs(&self) -> &NewSongs {
        &self.new_songs
    }

    /// Every tag the New songs screen shows, in the order they were created.
    pub fn review_tags(&self) -> Vec<String> {
        self.new_songs.tags(self.tag_colours.names())
    }

    pub fn is_reviewing(&self) -> bool {
        self.navigation.is_open(&Area::NewSongs) && self.teaching.is_none()
    }

    pub fn do_while_reviewing(&mut self, action: ReviewAction) {
        match action {
            ReviewAction::StepTag(nth) => {
                if let Some(tag) = self.review_tags().get(nth) {
                    self.new_songs.step_tag(tag);
                }
            }
            ReviewAction::ToggleSound(nth) => self.toggle_nth_sound(nth),
            ReviewAction::Confirm => {
                if let Some(id) = self.open_new_song() {
                    self.confirm_new_song(id);
                }
            }
            ReviewAction::Skip => self.change_queue(NewSongs::skip),
            ReviewAction::ClearAnswer => self.withdraw_confirmation(NewSongs::clear),
            ReviewAction::PreviousSong => self.change_queue(NewSongs::go_to_previous),
            ReviewAction::NextSong => self.change_queue(NewSongs::go_to_next),
        }
    }

    /// Switch the open song's nth sound tag, as the panel lists them.
    fn toggle_nth_sound(&mut self, nth: usize) {
        let Some(sound) = self
            .selected_details()
            .and_then(|details| details.sounds.get(nth))
            .cloned()
        else {
            return;
        };
        self.switch_sound_for_selected(sound.term, !sound.has_sound);
    }

    pub fn create_tag_while_reviewing(&mut self, typed: &str) {
        self.new_songs.create_tag(self.tag_colours.names(), typed);
    }

    pub fn review_song(&mut self, id: TrackId) {
        self.change_queue(|queue| queue.open_song(id));
    }

    /// Save every tag shown as the song's rating. The open song gives way to
    /// the next, also when it was confirmed already.
    pub fn confirm_new_song(&mut self, id: TrackId) {
        let request = self.take_request_id();
        let known = self.tag_colours.names();
        if let Some(to_save) = self.new_songs.confirm(id, known, request) {
            self.save_confirmation(request, id, to_save);
        }
        let is_done = self
            .new_songs
            .open()
            .is_some_and(|open| open.id() == id && open.is_settled());
        if is_done {
            self.change_queue(NewSongs::open_next_waiting);
        }
    }

    /// Confirm every song still waiting as it is filled in, the user's
    /// changes included. Skipped songs are left alone.
    pub fn confirm_all_guesses(&mut self) {
        let known = self.tag_colours.names().to_vec();
        for id in self.new_songs.waiting_ids() {
            let request = self.take_request_id();
            if let Some(to_save) = self.new_songs.confirm(id, &known, request) {
                self.save_confirmation(request, id, to_save);
            }
        }
        self.change_queue(NewSongs::open_next_waiting);
    }

    fn save_confirmation(&mut self, request: RequestId, track: TrackId, to_save: ToSave) {
        if !to_save.withdrawn.is_empty() {
            let request = self.take_request_id();
            self.queries.send(QueryCommand::UndoRatings {
                request,
                track,
                labels: to_save.withdrawn,
            });
        }
        self.queries.send(QueryCommand::RateTogether {
            request,
            track,
            ratings: to_save.ratings,
        });
    }

    pub fn undo_confirmation(&mut self) {
        self.withdraw_confirmation(NewSongs::undo);
    }

    fn withdraw_confirmation(
        &mut self,
        take_back: impl FnOnce(&mut NewSongs, RequestId) -> Option<(TrackId, Vec<String>)>,
    ) {
        let request = self.take_request_id();
        let before = self.open_new_song();
        let Some((track, labels)) = take_back(&mut self.new_songs, request) else {
            return;
        };
        self.queries.send(QueryCommand::UndoRatings {
            request,
            track,
            labels,
        });
        self.play_open_song_unless(before);
    }

    pub(super) fn play_or_pause_new_song(&mut self) {
        let Some(id) = self.open_new_song() else {
            return;
        };
        if self.player.has_loaded(id) {
            self.toggle_playback();
        } else {
            self.play_open_song();
        }
    }

    pub(super) fn jump_in_new_song(&mut self, by_secs: f64) {
        if let Some(song) = self.new_songs.open() {
            self.jump_in(song.listed().track.source.clone(), by_secs);
        }
    }

    /// Change the queue, and play the song that is open afterwards if it is another.
    fn change_queue(&mut self, change: impl FnOnce(&mut NewSongs)) {
        let before = self.open_new_song();
        change(&mut self.new_songs);
        self.play_open_song_unless(before);
    }

    /// Returns whether `request` was saving or undoing a confirmation.
    pub(super) fn confirmation_failed(&mut self, request: RequestId) -> bool {
        let before = self.open_new_song();
        let failed = self.new_songs.failed(request);
        self.play_open_song_unless(before);
        failed
    }

    /// Play the open song on arriving at the screen, unless it already is.
    pub(super) fn open_new_song(&self) -> Option<TrackId> {
        self.new_songs.open().map(ReviewedSong::id)
    }

    pub(super) fn play_open_song_unless(&mut self, already: Option<TrackId>) {
        if self.is_reviewing() && self.open_new_song() != already {
            self.play_open_song();
        }
    }

    /// Nothing plays once no song is left.
    fn play_open_song(&mut self) {
        match self.new_songs.open() {
            Some(song) => {
                let source = song.listed().track.source.clone();
                self.play_past_intro(source, self.new_songs.order());
            }
            None => self.playback.send(PlaybackCommand::Pause),
        }
    }
}

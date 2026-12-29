//! Putting a song away so it is not offered any more, and bringing it back.
//! It stays in its sets and keeps all it has.

use curria::catalog::TrackId;

use super::{LibraryState, Notice, SongOrder};
use crate::workers::QueryCommand;

impl LibraryState {
    pub fn hide_song(&mut self, song: TrackId) {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::HideSong { request, song });
    }

    pub fn show_song_again(&mut self, song: TrackId) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::ShowSongAgain { request, song });
    }

    pub fn is_hidden(&self, song: TrackId) -> bool {
        self.tracks
            .find(song)
            .is_some_and(|listed| listed.is_hidden())
    }

    /// The hidden songs, the one hidden latest first.
    pub fn hidden_order(&self) -> SongOrder {
        self.tracks
            .hidden()
            .iter()
            .map(|listed| listed.track.id())
            .collect()
    }

    pub(super) fn song_hidden(&mut self, song: TrackId) {
        self.navigation.leave_out(song);
        self.refresh_after_hiding();
        let message = format!("Hid {}", self.song_title(song));
        self.notices.push(Notice::Hidden { message, song });
    }

    /// A search made while the song was hidden did not find it.
    pub(super) fn song_shown_again(&mut self) {
        self.refresh_after_hiding();
        self.search_again();
    }

    fn refresh_after_hiding(&mut self) {
        self.refresh_tracks();
        self.set.ranking_is_outdated();
        self.reread_sounds();
        self.refresh_sources();
    }
}

#[cfg(test)]
#[path = "hiding_songs_tests.rs"]
mod tests;

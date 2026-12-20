//! What the app-wide keys do, whichever screen is open.

use super::teaching::JUMP_SECS;
use super::{Area, LibraryState, ReviewAction, TeachAction};

impl LibraryState {
    // ── Playback ────────────────────────────────────────────────────────

    /// Whether the playback keys have a song to act on.
    pub fn has_song_to_play(&self) -> bool {
        self.player.loaded().is_some() || self.screen_song_is_open()
    }

    /// Space: the song a run or New songs is asking about, otherwise the
    /// song that is loaded.
    pub fn play_or_pause_anything(&mut self) {
        if self.teaching.is_some() {
            self.play_or_pause_taught_song();
        } else if self.is_reviewing() {
            self.play_or_pause_new_song();
        } else {
            self.toggle_playback();
        }
    }

    pub fn jump_back(&mut self) {
        self.jump_by(-JUMP_SECS);
    }

    pub fn jump_forward(&mut self) {
        self.jump_by(JUMP_SECS);
    }

    /// The previous song: in a run or New songs, the one asked about before;
    /// elsewhere, the song above the loaded one in the open list.
    pub fn play_previous_song(&mut self) {
        self.play_song_beside(false);
    }

    pub fn play_next_song(&mut self) {
        self.play_song_beside(true);
    }

    fn screen_song_is_open(&self) -> bool {
        let taught = self
            .teaching
            .as_ref()
            .is_some_and(|run| run.current().is_some());
        taught || (self.is_reviewing() && self.new_songs.open().is_some())
    }

    fn jump_by(&mut self, by_secs: f64) {
        if self.teaching.is_some() {
            self.jump_in_taught_song(by_secs);
        } else if self.is_reviewing() {
            self.jump_in_new_song(by_secs);
        } else if let Some(source) = self.loaded_source() {
            self.jump_in(source, by_secs);
        }
    }

    fn play_song_beside(&mut self, later: bool) {
        if self.teaching.is_some() {
            let change = if later {
                TeachAction::NextSong
            } else {
                TeachAction::PreviousSong
            };
            self.do_while_teaching(change);
        } else if self.is_reviewing() {
            let change = if later {
                ReviewAction::NextSong
            } else {
                ReviewAction::PreviousSong
            };
            self.do_while_reviewing(change);
        } else if let Some(song) = self.listed_beside_loaded(later) {
            self.play(song, 0.0);
        }
    }

    fn loaded_source(&self) -> Option<curria::catalog::AudioSource> {
        let loaded = self.player.loaded()?;
        Some(self.tracks.find(loaded.track)?.track.source.clone())
    }

    fn listed_beside_loaded(&self, later: bool) -> Option<curria::catalog::TrackId> {
        let loaded = self.player.loaded()?.track;
        let songs = self.songs_in_open_area();
        let at = songs.iter().position(|song| song.track.id() == loaded)?;
        let beside = if later {
            at.checked_add(1)?
        } else {
            at.checked_sub(1)?
        };
        songs.get(beside).map(|song| song.track.id())
    }

    // ── Song lists ──────────────────────────────────────────────────────

    /// ↑ and ↓: select the song above or below, or the first one.
    pub fn select_listed_beside(&mut self, later: bool) {
        let songs = self.songs_in_open_area();
        let at = self
            .navigation
            .selected()
            .and_then(|selected| songs.iter().position(|song| song.track.id() == selected));
        let next = match at {
            Some(at) if later => (at + 1).min(songs.len() - 1),
            Some(at) => at.saturating_sub(1),
            None => 0,
        };
        if let Some(song) = songs.get(next) {
            self.select_song(song.track.id());
        }
    }

    /// Return: play the selected song from its start.
    pub fn play_selected(&mut self) {
        if let Some(song) = self.navigation.selected() {
            self.play(song, 0.0);
        }
    }

    /// Esc: give up the tag being created, otherwise clear the selection.
    pub fn cancel(&mut self) {
        if self.tag_draft.is_some() {
            self.leave_tag();
        } else {
            self.navigation.deselect();
        }
    }

    // ── Areas ───────────────────────────────────────────────────────────

    /// Open the area with the search box, unless the open one has it.
    pub fn open_area_with_search(&mut self) {
        if !matches!(self.navigation.current(), Area::Library | Area::Set(_)) {
            self.open_area(Area::Library);
        }
    }

    /// Open the tags and start on a new one.
    pub fn open_new_tag(&mut self) {
        self.open_area(Area::Tags);
        self.start_new_tag();
    }
}

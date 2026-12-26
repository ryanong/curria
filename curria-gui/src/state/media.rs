//! What the system's media controls ask for, and the song they show.

use super::LibraryState;
use crate::media::{MediaCommand, NowPlaying};

impl LibraryState {
    /// Play only starts or resumes and Pause only pauses, however often they
    /// arrive. The rest do what the window's keys do.
    pub(super) fn answer_media(&mut self, command: MediaCommand) {
        match command {
            MediaCommand::Play if self.player.is_playing() => {}
            MediaCommand::Play | MediaCommand::PlayOrPause => self.play_or_pause_anything(),
            MediaCommand::Pause if self.player.is_playing() => self.toggle_playback(),
            MediaCommand::Pause => {}
            MediaCommand::Next => self.play_next_song(),
            MediaCommand::Previous => self.play_previous_song(),
        }
    }

    pub fn now_playing(&self) -> Option<NowPlaying> {
        let loaded = self.player.loaded()?;
        let track = &self.tracks.find(loaded.track)?.track;
        Some(NowPlaying {
            track: loaded.track,
            title: track.display_title().to_string(),
            artist: track.tags.artist.clone(),
            duration_secs: loaded.duration_secs,
            position_secs: loaded.position_secs,
            playing: loaded.playing,
        })
    }
}

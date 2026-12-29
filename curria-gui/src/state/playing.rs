//! Playing songs, and following the list they were played from.

use curria::catalog::{AudioSource, TrackId};

use super::{LibraryState, Notice, Player, SongOrder, TrackRow, position_of_click};
use crate::playback::PlaybackEvent;
use crate::workers::PlaybackCommand;

impl LibraryState {
    pub fn player(&self) -> &Player {
        &self.player
    }

    /// The row of the song that is loaded in the player.
    pub fn playing_row(&self) -> Option<TrackRow> {
        let loaded = self.player.loaded()?;
        self.tracks.find(loaded.track).map(TrackRow::of)
    }

    /// Play a song from `fraction` of the way along it, from 0 to 1. Next and
    /// previous then follow `list`, where the user played it.
    pub fn play(&mut self, id: TrackId, fraction: f32, list: SongOrder) {
        let Some(source) = self
            .tracks
            .find(id)
            .map(|listed| listed.track.source.clone())
        else {
            return;
        };
        let from_secs = source
            .duration_secs
            .map_or(0.0, |duration| position_of_click(duration, fraction));
        self.play_from(source, from_secs, list);
    }

    /// Play the loaded song again from `fraction` of the way along it, still
    /// following the list it was played from.
    pub fn play_loaded(&mut self, fraction: f32) {
        if let Some(loaded) = self.player.loaded() {
            let (song, list) = (loaded.track, loaded.played_from.clone());
            self.play(song, fraction, list);
        }
    }

    /// Play the song the details panel shows. Only a song that is not loaded
    /// yet is played from `open_list`.
    pub fn play_in_details(&mut self, id: TrackId, fraction: f32, open_list: SongOrder) {
        if self.player.has_loaded(id) {
            self.play_loaded(fraction);
        } else {
            self.play(id, fraction, open_list);
        }
    }

    pub(super) fn play_from(&mut self, source: AudioSource, from_secs: f64, list: SongOrder) {
        if list == self.set_order() || list == self.hidden_order() {
            self.hidden_play_in = Some(list.clone());
        }
        self.player
            .requested(source.id, source.path.clone(), source.duration_secs, list);
        self.playback.send(PlaybackCommand::Play {
            path: source.path,
            from_secs,
        });
    }

    /// The play button on a song's row: pause or resume the song that is
    /// loaded, or start it from its beginning, following the row's `list`.
    pub fn play_or_pause(&mut self, id: TrackId, list: SongOrder) {
        match self.player.loaded() {
            Some(loaded) if loaded.track == id && !loaded.ended => self.toggle_playback(),
            _ => self.play(id, 0.0, list),
        }
    }

    pub fn toggle_playback(&mut self) {
        let Some(loaded) = self.player.loaded() else {
            return;
        };
        match (loaded.playing, loaded.ended) {
            (true, _) => self.playback.send(PlaybackCommand::Pause),
            (false, true) => self.play_loaded(0.0),
            (false, false) => self.playback.send(PlaybackCommand::Resume),
        }
    }

    pub(super) fn playback_happened(&mut self, event: PlaybackEvent) {
        self.player.apply(&event);
        match event {
            PlaybackEvent::Outputs(outputs) => self.outputs_listed(outputs),
            PlaybackEvent::PlayingThrough(in_use) => self.playing_through(in_use),
            PlaybackEvent::CouldNotPlay { reason, .. } => {
                self.notices.push(Notice::Error(reason.to_string()))
            }
            PlaybackEvent::OutputLost { reason } => {
                self.notices
                    .push(Notice::Error(format!("{reason}. Playback is paused.")));
            }
            _ => {}
        }
    }
}

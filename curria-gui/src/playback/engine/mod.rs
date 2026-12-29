use curria::infra::config::Volume;

use super::song::{Output, OutputInUse, PlaybackEvent, Song, SongOpener};

const QUEUE_AHEAD_SECS: f64 = 0.5;

pub struct Engine {
    opener: Box<dyn SongOpener>,
    output: Box<dyn Output>,
    current: Option<Current>,
    events: Vec<PlaybackEvent>,
    reported_output: Option<OutputInUse>,
}

struct Current {
    path: String,
    song: Box<dyn Song>,
    rate: u32,
    origin_frame: u64,
    pushed_frames: u64,
    song_ended: bool,
    playing: bool,
    scratch: Vec<f32>,
}

impl Current {
    fn heard_frames(&self, queued: usize) -> u64 {
        self.origin_frame + self.pushed_frames.saturating_sub(queued as u64)
    }
}

impl Engine {
    pub fn new(opener: Box<dyn SongOpener>, output: Box<dyn Output>) -> Self {
        Self {
            opener,
            output,
            current: None,
            events: Vec::new(),
            reported_output: None,
        }
    }

    /// Open the output ahead of the first song, which would otherwise wait for
    /// it. A failure is left for `play` to report, if it is still there by then.
    pub fn warm_up(&mut self) {
        let _ = self.ready_output();
    }

    /// Play through the output named `name`, or the system default for `None`.
    /// A song that is playing carries on from where it is.
    pub fn choose_output(&mut self, name: Option<String>) {
        self.output.choose(name);
        match self.current.is_some() {
            true => self.reopen_where_it_is(),
            false => self.warm_up(),
        }
    }

    pub fn set_volume(&mut self, volume: Volume) {
        self.output.set_volume(volume);
    }

    /// Say which outputs there are, as `names` gives them.
    pub fn list_outputs(&mut self, names: Vec<String>) {
        self.events.push(PlaybackEvent::Outputs(names));
    }

    pub fn play(&mut self, path: &str, from_secs: f64) {
        let rate = match self.ready_output() {
            Ok(rate) => rate,
            Err(reason) => return self.events.push(PlaybackEvent::OutputLost { reason }),
        };
        let mut song = match self.opener.open(path, rate) {
            Ok(song) => song,
            Err(reason) => {
                return self.events.push(PlaybackEvent::CouldNotPlay {
                    path: path.to_string(),
                    reason,
                });
            }
        };
        if from_secs > 0.0 && song.seek(from_secs).is_err() {
            return self.events.push(PlaybackEvent::CouldNotPlay {
                path: path.to_string(),
                reason: super::OpenError::Unreadable("it cannot be played from there".into()),
            });
        }
        self.output.clear();
        self.output.set_running(true);
        let duration_secs = song.duration_secs();
        self.current = Some(Current {
            path: path.to_string(),
            song,
            rate,
            origin_frame: (from_secs * rate as f64) as u64,
            pushed_frames: 0,
            song_ended: false,
            playing: true,
            scratch: Vec::new(),
        });
        self.events.push(PlaybackEvent::Started {
            path: path.to_string(),
            duration_secs,
            from_secs,
        });
    }

    pub fn pause(&mut self) {
        let Some(current) = self.current.as_mut().filter(|current| current.playing) else {
            return;
        };
        current.playing = false;
        self.output.set_running(false);
        self.events.push(PlaybackEvent::Paused);
    }

    pub fn resume(&mut self) {
        if self.current.as_ref().is_none_or(|current| current.playing) {
            return;
        }
        if let Err(reason) = self.ready_output() {
            return self.events.push(PlaybackEvent::OutputLost { reason });
        }
        if let Some(current) = self.current.as_mut() {
            current.playing = true;
        }
        self.output.set_running(true);
        self.events.push(PlaybackEvent::Resumed);
    }

    pub fn seek(&mut self, secs: f64) {
        let Some(current) = self.current.as_mut() else {
            return;
        };
        if current.song.seek(secs).is_err() {
            let path = current.path.clone();
            let reason = super::OpenError::Unreadable("it cannot be played from there".into());
            return self
                .events
                .push(PlaybackEvent::CouldNotPlay { path, reason });
        }
        self.output.clear();
        current.origin_frame = (secs * current.rate as f64) as u64;
        current.pushed_frames = 0;
        current.song_ended = false;
        self.events.push(PlaybackEvent::Position { secs });
    }

    pub fn stop(&mut self) {
        if self.current.take().is_some() {
            self.output.clear();
            self.events.push(PlaybackEvent::Stopped);
        }
    }

    pub fn tick(&mut self) {
        if self.current.as_ref().is_some_and(|current| current.playing) && self.output.is_lost() {
            return self.pause_for_lost_output();
        }
        self.top_up_output();
        self.finish_when_heard();
    }

    pub fn position_secs(&self) -> Option<f64> {
        let current = self.current.as_ref()?;
        Some(current.heard_frames(self.output.queued_frames()) as f64 / current.rate as f64)
    }

    pub fn is_playing(&self) -> bool {
        self.current.as_ref().is_some_and(|current| current.playing)
    }

    pub fn take_events(&mut self) -> Vec<PlaybackEvent> {
        std::mem::take(&mut self.events)
    }

    /// Make the output ready, saying which one it is whenever that changes.
    fn ready_output(&mut self) -> Result<u32, String> {
        let rate = self.output.ensure_ready()?;
        let in_use = self.output.playing_through();
        if in_use != self.reported_output {
            self.reported_output = in_use.clone();
            if let Some(in_use) = in_use {
                self.events.push(PlaybackEvent::PlayingThrough(in_use));
            }
        }
        Ok(rate)
    }

    /// Open the song again for the output now chosen, at the point heard.
    fn reopen_where_it_is(&mut self) {
        let Some(secs) = self.position_secs() else {
            return;
        };
        let Some(current) = self.current.take() else {
            return;
        };
        self.output.clear();
        let rate = match self.ready_output() {
            Ok(rate) => rate,
            Err(reason) => return self.events.push(PlaybackEvent::OutputLost { reason }),
        };
        let mut song = match self.opener.open(&current.path, rate) {
            Ok(song) => song,
            Err(reason) => {
                return self.events.push(PlaybackEvent::CouldNotPlay {
                    path: current.path,
                    reason,
                });
            }
        };
        let _ = song.seek(secs);
        self.output.set_running(current.playing);
        self.current = Some(Current {
            song,
            rate,
            origin_frame: (secs * rate as f64) as u64,
            pushed_frames: 0,
            song_ended: false,
            scratch: Vec::new(),
            ..current
        });
        self.events.push(PlaybackEvent::Position { secs });
    }

    fn pause_for_lost_output(&mut self) {
        if let Some(current) = self.current.as_mut() {
            current.playing = false;
        }
        self.output.set_running(false);
        self.events.push(PlaybackEvent::OutputLost {
            reason: "The audio output was lost".into(),
        });
    }

    fn top_up_output(&mut self) {
        let Some(current) = self.current.as_mut().filter(|c| c.playing && !c.song_ended) else {
            return;
        };
        let wanted = (QUEUE_AHEAD_SECS * current.rate as f64) as usize;
        while self.output.queued_frames() < wanted && !current.song_ended {
            current.scratch.clear();
            match current.song.read(&mut current.scratch) {
                Ok(more) => current.song_ended = !more,
                Err(_) => current.song_ended = true,
            }
            current.pushed_frames += (current.scratch.len() / 2) as u64;
            self.output.push(&current.scratch);
        }
    }

    /// The song ends when its last sound has been heard, not when it was read.
    fn finish_when_heard(&mut self) {
        let finished = self.current.as_ref().is_some_and(|current| {
            current.playing && current.song_ended && self.output.queued_frames() == 0
        });
        if finished {
            self.current = None;
            self.events.push(PlaybackEvent::Finished);
        }
    }
}

#[cfg(test)]
mod tests;

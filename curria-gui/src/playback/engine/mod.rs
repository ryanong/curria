use super::song::{Output, PlaybackEvent, Song, SongOpener};

const QUEUE_AHEAD_SECS: f64 = 0.5;

pub struct Engine {
    opener: Box<dyn SongOpener>,
    output: Box<dyn Output>,
    current: Option<Current>,
    events: Vec<PlaybackEvent>,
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
        }
    }

    /// Open the output ahead of the first song, which would otherwise wait for
    /// it. A failure is left for `play` to report, if it is still there by then.
    pub fn warm_up(&mut self) {
        let _ = self.output.ensure_ready();
    }

    pub fn play(&mut self, path: &str, from_secs: f64) {
        let rate = match self.output.ensure_ready() {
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
        if let Err(reason) = self.output.ensure_ready() {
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

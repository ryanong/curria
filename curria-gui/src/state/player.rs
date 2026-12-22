use curria::catalog::TrackId;

use crate::playback::PlaybackEvent;

#[derive(Default)]
pub struct Player {
    requested: Option<Loaded>,
    loaded: Option<Loaded>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub track: TrackId,
    pub path: String,
    pub duration_secs: Option<f64>,
    pub position_secs: f64,
    pub playing: bool,
    pub ended: bool,
}

impl Loaded {
    /// The position `by_secs` away, kept inside the song and at least
    /// `before_end` short of its end.
    pub fn position_after(&self, by_secs: f64, before_end: f64) -> f64 {
        let latest = self
            .duration_secs
            .map_or(f64::INFINITY, |duration| (duration - before_end).max(0.0));
        (self.position_secs + by_secs).clamp(0.0, latest)
    }
}

impl Player {
    pub fn requested(&mut self, track: TrackId, path: String, duration_secs: Option<f64>) {
        self.requested = Some(Loaded {
            track,
            path,
            duration_secs,
            position_secs: 0.0,
            playing: false,
            ended: false,
        });
    }

    pub fn apply(&mut self, event: &PlaybackEvent) {
        match event {
            PlaybackEvent::Started {
                path,
                duration_secs,
                from_secs,
            } => self.start(path, *duration_secs, *from_secs),
            PlaybackEvent::Position { secs } => self.move_to(*secs),
            PlaybackEvent::Resumed => self.set_playing(true),
            PlaybackEvent::Paused | PlaybackEvent::OutputLost { .. } => self.set_playing(false),
            PlaybackEvent::Stopped => self.loaded = None,
            PlaybackEvent::Finished => self.finish(),
            PlaybackEvent::CouldNotPlay { path, .. } => drop(self.take_request_for(path)),
            PlaybackEvent::PlayingThrough(_) | PlaybackEvent::Outputs(_) => {}
        }
    }

    pub fn loaded(&self) -> Option<&Loaded> {
        self.loaded.as_ref()
    }

    pub fn has_loaded(&self, track: TrackId) -> bool {
        self.loaded
            .as_ref()
            .is_some_and(|loaded| loaded.track == track)
    }

    pub fn is_playing(&self) -> bool {
        self.loaded.as_ref().is_some_and(|loaded| loaded.playing)
    }

    pub fn playhead(&self, track: TrackId) -> Option<f32> {
        let loaded = self
            .loaded
            .as_ref()
            .filter(|loaded| loaded.track == track)?;
        let duration = loaded.duration_secs.filter(|duration| *duration > 0.0)?;
        Some((loaded.position_secs / duration).clamp(0.0, 1.0) as f32)
    }

    /// Whether `path` is the song last asked for and it has not started yet.
    pub fn is_opening(&self, path: &str) -> bool {
        self.requested
            .as_ref()
            .is_some_and(|requested| requested.path == path)
    }

    /// An answer about an earlier song leaves the latest request waiting.
    fn take_request_for(&mut self, path: &str) -> Option<Loaded> {
        self.requested.take_if(|requested| requested.path == path)
    }

    fn start(&mut self, path: &str, duration_secs: Option<f64>, from_secs: f64) {
        let Some(requested) = self.take_request_for(path) else {
            return;
        };
        self.loaded = Some(Loaded {
            duration_secs: duration_secs.or(requested.duration_secs),
            position_secs: from_secs,
            playing: true,
            ended: false,
            ..requested
        });
    }

    fn move_to(&mut self, secs: f64) {
        if let Some(loaded) = &mut self.loaded {
            loaded.position_secs = secs;
        }
    }

    fn set_playing(&mut self, playing: bool) {
        if let Some(loaded) = &mut self.loaded {
            loaded.playing = playing;
        }
    }

    /// At the end the song stays loaded, back at its start, so playing it
    fn finish(&mut self) {
        if let Some(loaded) = &mut self.loaded {
            loaded.playing = false;
            loaded.ended = true;
            loaded.position_secs = 0.0;
        }
    }
}

pub fn position_of_click(duration_secs: f64, fraction: f32) -> f64 {
    duration_secs * f64::from(fraction.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn started(player: &mut Player, track: i64, path: &str, duration: f64, from: f64) {
        player.requested(TrackId(track), path.into(), Some(duration));
        player.apply(&PlaybackEvent::Started {
            path: path.into(),
            duration_secs: Some(duration),
            from_secs: from,
        });
    }

    #[test]
    fn a_click_at_the_start_plays_from_the_start() {
        assert_eq!(position_of_click(240.0, 0.0), 0.0);
    }

    #[test]
    fn a_click_in_the_middle_plays_from_half_way() {
        assert_eq!(position_of_click(240.0, 0.5), 120.0);
    }

    #[test]
    fn a_click_at_the_end_plays_from_the_end() {
        assert_eq!(position_of_click(240.0, 1.0), 240.0);
    }

    #[test]
    fn a_click_three_quarters_along_four_minutes_plays_from_three_minutes() {
        assert_eq!(position_of_click(240.0, 0.75), 180.0);
    }

    #[test]
    fn a_jump_stays_inside_the_song() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 240.0, 235.0);

        let loaded = player.loaded().unwrap();

        assert_eq!(loaded.position_after(10.0, 1.0), 239.0);
        assert_eq!(loaded.position_after(-300.0, 1.0), 0.0);
    }

    #[test]
    fn a_song_that_started_is_loaded_and_playing() {
        let mut player = Player::default();

        started(&mut player, 1, "/music/a.mp3", 240.0, 60.0);

        assert_eq!(player.playhead(TrackId(1)), Some(0.25));
        assert!(player.is_playing());
    }

    #[test]
    fn the_playhead_shows_only_on_the_song_that_is_loaded() {
        let mut player = Player::default();

        started(&mut player, 1, "/music/a.mp3", 240.0, 60.0);

        assert_eq!(player.playhead(TrackId(2)), None);
    }

    #[test]
    fn a_song_that_could_not_be_played_leaves_the_loaded_song_alone() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 240.0, 0.0);
        player.requested(TrackId(2), "/music/gone.mp3".into(), None);

        player.apply(&PlaybackEvent::CouldNotPlay {
            path: "/music/gone.mp3".into(),
            reason: crate::playback::OpenError::Missing,
        });

        assert_eq!(player.loaded().map(|loaded| loaded.track), Some(TrackId(1)));
        assert!(player.is_playing());
    }

    #[test]
    fn a_song_passed_over_before_it_started_does_not_hide_the_next() {
        let mut player = Player::default();
        player.requested(TrackId(1), "/music/a.mp3".into(), None);
        player.requested(TrackId(2), "/music/b.mp3".into(), None);

        for path in ["/music/a.mp3", "/music/b.mp3"] {
            player.apply(&PlaybackEvent::Started {
                path: path.into(),
                duration_secs: None,
                from_secs: 0.0,
            });
        }

        assert!(player.has_loaded(TrackId(2)));
    }

    #[test]
    fn a_lost_output_pauses_at_the_same_place() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 240.0, 0.0);
        player.apply(&PlaybackEvent::Position { secs: 24.0 });

        player.apply(&PlaybackEvent::OutputLost {
            reason: "unplugged".into(),
        });

        assert!(!player.is_playing());
        assert_eq!(player.playhead(TrackId(1)), Some(0.1));
    }

    #[test]
    fn at_the_end_the_song_stays_loaded_back_at_its_start() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 240.0, 200.0);

        player.apply(&PlaybackEvent::Finished);

        assert!(!player.is_playing());
        assert_eq!(player.playhead(TrackId(1)), Some(0.0));
    }
}

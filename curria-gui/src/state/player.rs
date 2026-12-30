use std::sync::Arc;

use curria::catalog::TrackId;

use super::clock::clock_words;
use crate::playback::PlaybackEvent;

/// A list's songs in the order it showed them.
pub type SongOrder = Arc<[TrackId]>;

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
    /// The list it was played from, which next and previous follow.
    pub played_from: SongOrder,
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

    /// The time reached, `1:32`.
    pub fn time_words(&self) -> String {
        clock_words(self.position_secs as u64)
    }

    /// `6:04`, when the length is known.
    pub fn length_words(&self) -> Option<String> {
        self.duration_secs
            .map(|secs| clock_words(secs.round() as u64))
    }
}

impl Player {
    pub fn requested(
        &mut self,
        track: TrackId,
        path: String,
        duration_secs: Option<f64>,
        played_from: SongOrder,
    ) {
        self.requested = Some(Loaded {
            track,
            path,
            duration_secs,
            position_secs: 0.0,
            playing: false,
            ended: false,
            played_from,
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

    /// The nearest song before or after the loaded one, in the list it was
    /// played from, that `is_there` still finds.
    pub fn song_beside(&self, later: bool, is_there: impl Fn(TrackId) -> bool) -> Option<TrackId> {
        let loaded = self.loaded()?;
        let songs = &loaded.played_from;
        let at = songs.iter().position(|&song| song == loaded.track)?;
        if later {
            songs[at + 1..].iter().copied().find(|&song| is_there(song))
        } else {
            songs[..at]
                .iter()
                .rev()
                .copied()
                .find(|&song| is_there(song))
        }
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
        player.requested(
            TrackId(track),
            path.into(),
            Some(duration),
            SongOrder::default(),
        );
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
    fn the_time_follows_the_song_as_it_plays() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 364.2, 0.0);

        player.apply(&PlaybackEvent::Position { secs: 92.9 });

        let loaded = player.loaded().unwrap();
        assert_eq!(loaded.time_words(), "1:32");
        assert_eq!(loaded.length_words().as_deref(), Some("6:04"));
    }

    #[test]
    fn the_time_follows_a_jump() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 364.0, 92.0);

        player.apply(&PlaybackEvent::Position { secs: 102.0 });

        assert_eq!(player.loaded().unwrap().time_words(), "1:42");
    }

    #[test]
    fn a_song_over_an_hour_shows_its_hours() {
        let mut player = Player::default();

        started(&mut player, 1, "/music/mix.mp3", 4360.0, 3725.0);

        let loaded = player.loaded().unwrap();
        assert_eq!(loaded.time_words(), "1:02:05");
        assert_eq!(loaded.length_words().as_deref(), Some("1:12:40"));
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
    fn a_paused_song_keeps_its_playhead() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 240.0, 120.0);

        player.apply(&PlaybackEvent::Paused);

        assert_eq!(player.playhead(TrackId(1)), Some(0.5));
    }

    #[test]
    fn the_playhead_moves_to_the_next_song_when_it_starts() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 240.0, 120.0);

        started(&mut player, 2, "/music/b.mp3", 200.0, 50.0);

        assert_eq!(player.playhead(TrackId(1)), None);
        assert_eq!(player.playhead(TrackId(2)), Some(0.25));
    }

    #[test]
    fn a_song_that_could_not_be_played_leaves_the_loaded_song_alone() {
        let mut player = Player::default();
        started(&mut player, 1, "/music/a.mp3", 240.0, 0.0);
        player.requested(
            TrackId(2),
            "/music/gone.mp3".into(),
            None,
            SongOrder::default(),
        );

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
        player.requested(
            TrackId(1),
            "/music/a.mp3".into(),
            None,
            SongOrder::default(),
        );
        player.requested(
            TrackId(2),
            "/music/b.mp3".into(),
            None,
            SongOrder::default(),
        );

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

    fn playing_from(track: i64, list: &[i64]) -> Player {
        let mut player = Player::default();
        let list = list.iter().map(|&id| TrackId(id)).collect();
        player.requested(TrackId(track), "/music/a.mp3".into(), None, list);
        player.apply(&PlaybackEvent::Started {
            path: "/music/a.mp3".into(),
            duration_secs: None,
            from_secs: 0.0,
        });
        player
    }

    #[test]
    fn the_songs_beside_the_loaded_one_are_those_around_it_in_its_list() {
        let player = playing_from(1, &[3, 1, 2]);

        assert_eq!(player.song_beside(false, |_| true), Some(TrackId(3)));
        assert_eq!(player.song_beside(true, |_| true), Some(TrackId(2)));
    }

    #[test]
    fn nothing_comes_before_the_first_song() {
        let player = playing_from(3, &[3, 1, 2]);

        assert_eq!(player.song_beside(false, |_| true), None);
    }

    #[test]
    fn nothing_comes_after_the_last_song() {
        let player = playing_from(2, &[3, 1, 2]);

        assert_eq!(player.song_beside(true, |_| true), None);
    }

    #[test]
    fn songs_that_have_gone_are_skipped() {
        let player = playing_from(1, &[1, 2, 3]);

        let next = player.song_beside(true, |song| song != TrackId(2));

        assert_eq!(next, Some(TrackId(3)));
    }

    #[test]
    fn a_song_that_cannot_be_played_leaves_the_list_as_it_was() {
        let mut player = playing_from(1, &[1, 2]);
        let other_list = [TrackId(9), TrackId(1)].into();
        player.requested(TrackId(9), "/music/gone.mp3".into(), None, other_list);

        player.apply(&PlaybackEvent::CouldNotPlay {
            path: "/music/gone.mp3".into(),
            reason: crate::playback::OpenError::Missing,
        });

        assert_eq!(player.song_beside(true, |_| true), Some(TrackId(2)));
    }
}

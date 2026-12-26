use std::time::Instant;

use curria::catalog::TrackId;

/// How far the position may be from where the system expects it.
const DRIFT_SECS: f64 = 1.0;

/// The loaded song, as the system shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub track: TrackId,
    pub title: String,
    pub artist: Option<String>,
    pub duration_secs: Option<f64>,
    pub position_secs: f64,
    pub playing: bool,
}

impl NowPlaying {
    /// Whether only the position may differ.
    fn is_same_but_for_position(&self, other: &Self) -> bool {
        let moved = Self {
            position_secs: other.position_secs,
            ..self.clone()
        };
        moved == *other
    }

    fn position_after(&self, elapsed_secs: f64) -> f64 {
        if self.playing {
            self.position_secs + elapsed_secs
        } else {
            self.position_secs
        }
    }
}

/// Where the loaded song is shown; `None` clears it.
pub trait NowPlayingDisplay {
    fn show(&mut self, song: Option<&NowPlaying>);
}

/// Passes on only what the display cannot work out: it moves the position of
/// a playing song by itself.
pub struct NowPlayingPublisher<D> {
    display: D,
    shown: Option<(NowPlaying, Instant)>,
}

impl<D: NowPlayingDisplay> NowPlayingPublisher<D> {
    pub fn new(display: D) -> Self {
        Self {
            display,
            shown: None,
        }
    }

    pub fn follow(&mut self, song: Option<NowPlaying>, now: Instant) {
        if self.already_shows(song.as_ref(), now) {
            return;
        }
        self.display.show(song.as_ref());
        self.shown = song.map(|song| (song, now));
    }

    fn already_shows(&self, song: Option<&NowPlaying>, now: Instant) -> bool {
        match (&self.shown, song) {
            (None, None) => true,
            (Some((shown, at)), Some(song)) => {
                let expected = shown.position_after((now - *at).as_secs_f64());
                shown.is_same_but_for_position(song)
                    && (song.position_secs - expected).abs() <= DRIFT_SECS
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[derive(Default)]
    struct Shown(Vec<Option<NowPlaying>>);

    impl NowPlayingDisplay for Shown {
        fn show(&mut self, song: Option<&NowPlaying>) {
            self.0.push(song.cloned());
        }
    }

    fn song_at(position_secs: f64) -> NowPlaying {
        NowPlaying {
            track: TrackId(1),
            title: "Sunday Drums".into(),
            artist: Some("Ana".into()),
            duration_secs: Some(240.0),
            position_secs,
            playing: true,
        }
    }

    /// A publisher that showed the song playing from 60 seconds at the time given.
    fn playing_from_a_minute() -> (NowPlayingPublisher<Shown>, Instant) {
        let start = Instant::now();
        let mut publisher = NowPlayingPublisher::new(Shown::default());
        publisher.follow(Some(song_at(60.0)), start);
        publisher.display.0.clear();
        (publisher, start)
    }

    #[test]
    fn nothing_is_shown_before_a_song_is_loaded() {
        let mut publisher = NowPlayingPublisher::new(Shown::default());

        publisher.follow(None, Instant::now());

        assert_eq!(publisher.display.0, []);
    }

    #[test]
    fn the_first_song_is_shown() {
        let mut publisher = NowPlayingPublisher::new(Shown::default());

        publisher.follow(Some(song_at(0.0)), Instant::now());

        assert_eq!(publisher.display.0, [Some(song_at(0.0))]);
    }

    #[test]
    fn playing_on_is_not_shown_again() {
        let (mut publisher, start) = playing_from_a_minute();

        publisher.follow(Some(song_at(65.0)), start + Duration::from_secs(5));

        assert_eq!(publisher.display.0, []);
    }

    #[test]
    fn another_song_is_shown() {
        let (mut publisher, start) = playing_from_a_minute();
        let copy = NowPlaying {
            track: TrackId(2),
            ..song_at(60.0)
        };

        publisher.follow(Some(copy.clone()), start);

        assert_eq!(publisher.display.0, [Some(copy)]);
    }

    #[test]
    fn a_pause_is_shown() {
        let (mut publisher, start) = playing_from_a_minute();
        let paused = NowPlaying {
            playing: false,
            ..song_at(62.0)
        };

        publisher.follow(Some(paused.clone()), start + Duration::from_secs(2));

        assert_eq!(publisher.display.0, [Some(paused)]);
    }

    #[test]
    fn a_jump_is_shown() {
        let (mut publisher, start) = playing_from_a_minute();

        publisher.follow(Some(song_at(72.0)), start + Duration::from_secs(2));

        assert_eq!(publisher.display.0, [Some(song_at(72.0))]);
    }

    #[test]
    fn a_jump_while_paused_is_shown() {
        let (mut publisher, start) = playing_from_a_minute();
        let paused_at = |position_secs| NowPlaying {
            playing: false,
            ..song_at(position_secs)
        };
        publisher.follow(Some(paused_at(60.0)), start);
        publisher.display.0.clear();

        publisher.follow(Some(paused_at(70.0)), start + Duration::from_secs(10));

        assert_eq!(publisher.display.0, [Some(paused_at(70.0))]);
    }

    #[test]
    fn the_end_is_shown_as_paused_at_the_start() {
        let (mut publisher, start) = playing_from_a_minute();
        let ended = NowPlaying {
            playing: false,
            ..song_at(0.0)
        };

        publisher.follow(Some(ended.clone()), start + Duration::from_secs(180));

        assert_eq!(publisher.display.0, [Some(ended)]);
    }

    #[test]
    fn unloading_the_song_clears_it() {
        let (mut publisher, start) = playing_from_a_minute();

        publisher.follow(None, start);

        assert_eq!(publisher.display.0, [None]);
    }
}

use std::sync::{Arc, Mutex};

use super::*;
use crate::playback::{OpenError, Output, OutputInUse, PlaybackEvent, Song, SongOpener};

const RATE: u32 = 100;

#[derive(Clone, Default)]
struct FakeOutput(Arc<Mutex<Heard>>);

#[derive(Default)]
struct Heard {
    queued: usize,
    lost: bool,
    open: bool,
    running: bool,
    chosen: Option<String>,
}

impl FakeOutput {
    fn hear(&self, secs: f64) {
        let mut heard = self.0.lock().unwrap();
        heard.queued = heard.queued.saturating_sub((secs * RATE as f64) as usize);
    }

    fn unplug(&self) {
        self.0.lock().unwrap().lost = true;
    }

    fn plug_in(&self) {
        self.0.lock().unwrap().lost = false;
    }
}

impl Output for FakeOutput {
    fn ensure_ready(&mut self) -> Result<u32, String> {
        let mut heard = self.0.lock().unwrap();
        heard.open = !heard.lost;
        match heard.lost {
            true => Err("No audio output".into()),
            false => Ok(RATE),
        }
    }

    fn queued_frames(&self) -> usize {
        self.0.lock().unwrap().queued
    }

    fn push(&mut self, stereo: &[f32]) {
        self.0.lock().unwrap().queued += stereo.len() / 2;
    }

    fn clear(&mut self) {
        self.0.lock().unwrap().queued = 0;
    }

    fn set_running(&mut self, running: bool) {
        self.0.lock().unwrap().running = running;
    }

    fn is_lost(&self) -> bool {
        self.0.lock().unwrap().lost
    }

    fn choose(&mut self, name: Option<String>) {
        self.0.lock().unwrap().chosen = name;
    }

    fn set_volume(&mut self, _: Volume) {}

    fn playing_through(&self) -> Option<OutputInUse> {
        let heard = self.0.lock().unwrap();
        heard.open.then(|| OutputInUse {
            name: heard.chosen.clone().unwrap_or_else(|| "Speakers".into()),
            stands_in: false,
        })
    }
}

struct FakeSongs {
    length_secs: u32,
    opened: Arc<Mutex<Vec<String>>>,
    seeks: Arc<Mutex<Vec<f64>>>,
}

struct FakeSong {
    remaining_secs: u32,
    seeks: Arc<Mutex<Vec<f64>>>,
    length_secs: u32,
}

impl SongOpener for FakeSongs {
    fn open(&self, path: &str, _: u32) -> Result<Box<dyn Song>, OpenError> {
        if path.contains("missing") {
            return Err(OpenError::Missing);
        }
        self.opened.lock().unwrap().push(path.to_string());
        Ok(Box::new(FakeSong {
            remaining_secs: self.length_secs,
            seeks: self.seeks.clone(),
            length_secs: self.length_secs,
        }))
    }
}

impl Song for FakeSong {
    fn duration_secs(&self) -> Option<f64> {
        Some(self.length_secs as f64)
    }

    fn seek(&mut self, secs: f64) -> anyhow::Result<()> {
        self.seeks.lock().unwrap().push(secs);
        self.remaining_secs = self.length_secs - secs as u32;
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<f32>) -> anyhow::Result<bool> {
        if self.remaining_secs == 0 {
            return Ok(false);
        }
        self.remaining_secs -= 1;
        out.extend(std::iter::repeat_n(0.0, RATE as usize * 2));
        Ok(true)
    }
}

struct Rig {
    engine: Engine,
    output: FakeOutput,
    opened: Arc<Mutex<Vec<String>>>,
    seeks: Arc<Mutex<Vec<f64>>>,
}

fn rig(length_secs: u32) -> Rig {
    let output = FakeOutput::default();
    let opened = Arc::new(Mutex::new(Vec::new()));
    let seeks = Arc::new(Mutex::new(Vec::new()));
    let songs = FakeSongs {
        length_secs,
        opened: opened.clone(),
        seeks: seeks.clone(),
    };
    Rig {
        engine: Engine::new(Box::new(songs), Box::new(output.clone())),
        output,
        opened,
        seeks,
    }
}

#[test]
fn warming_up_opens_the_output_before_any_song_plays() {
    let mut rig = rig(360);

    rig.engine.warm_up();

    assert!(rig.output.0.lock().unwrap().open);
    assert!(!rig.engine.is_playing());
}

#[test]
fn warming_up_without_an_output_says_nothing_until_a_song_is_played() {
    let mut rig = rig(360);
    rig.output.unplug();

    rig.engine.warm_up();
    assert!(rig.engine.take_events().is_empty());
    rig.engine.play("/music/song.mp3", 0.0);

    assert!(matches!(
        rig.engine.take_events().as_slice(),
        [PlaybackEvent::OutputLost { .. }]
    ));
}

#[test]
fn a_song_plays_from_the_point_chosen() {
    let mut rig = rig(360);

    rig.engine.play("/music/long.mp3", 180.0);
    rig.engine.tick();

    assert_eq!(*rig.seeks.lock().unwrap(), vec![180.0]);
    assert_eq!(rig.engine.position_secs(), Some(180.0));
}

#[test]
fn the_position_follows_what_has_been_heard() {
    let mut rig = rig(360);
    rig.engine.play("/music/long.mp3", 10.0);
    rig.engine.tick();

    rig.output.hear(0.25);

    assert_eq!(rig.engine.position_secs(), Some(10.25));
}

#[test]
fn seeking_moves_the_position_and_drops_what_was_queued() {
    let mut rig = rig(360);
    rig.engine.play("/music/long.mp3", 0.0);
    rig.engine.tick();

    rig.engine.seek(120.0);

    assert_eq!(rig.output.queued_frames(), 0);
    assert_eq!(rig.engine.position_secs(), Some(120.0));
}

#[test]
fn pausing_keeps_the_position_and_resuming_continues_from_it() {
    let mut rig = rig(360);
    rig.engine.play("/music/long.mp3", 30.0);
    rig.engine.tick();
    rig.output.hear(0.5);

    rig.engine.pause();
    rig.engine.tick();
    let paused_at = rig.engine.position_secs();
    rig.engine.resume();

    assert_eq!(paused_at, Some(30.5));
    assert!(rig.engine.is_playing());
    assert_eq!(rig.engine.position_secs(), Some(30.5));
}

#[test]
fn the_song_finishes_when_its_last_sound_has_been_heard() {
    let mut rig = rig(1);
    rig.engine.play("/music/short.mp3", 0.0);
    rig.engine.tick();
    rig.engine.take_events();

    let finished_before_heard = {
        rig.engine.tick();
        rig.engine.take_events().contains(&PlaybackEvent::Finished)
    };
    rig.output.hear(1.0);
    rig.engine.tick();

    assert!(!finished_before_heard);
    assert_eq!(rig.engine.take_events(), vec![PlaybackEvent::Finished]);
    assert_eq!(rig.engine.position_secs(), None);
}

#[test]
fn playing_again_after_the_end_starts_from_the_beginning() {
    let mut rig = rig(1);
    rig.engine.play("/music/short.mp3", 0.0);
    rig.engine.tick();
    rig.output.hear(1.0);
    rig.engine.tick();

    rig.engine.play("/music/short.mp3", 0.0);

    assert_eq!(rig.engine.position_secs(), Some(0.0));
}

#[test]
fn starting_a_song_replaces_the_one_playing() {
    let mut rig = rig(360);
    rig.engine.play("/music/first.mp3", 0.0);
    rig.engine.tick();

    rig.engine.play("/music/second.mp3", 5.0);

    assert_eq!(rig.output.queued_frames(), 0);
    assert_eq!(rig.engine.position_secs(), Some(5.0));
    assert_eq!(
        *rig.opened.lock().unwrap(),
        vec!["/music/first.mp3", "/music/second.mp3"]
    );
}

#[test]
fn a_missing_file_is_reported_and_the_song_playing_carries_on() {
    let mut rig = rig(360);
    rig.engine.play("/music/first.mp3", 20.0);
    rig.engine.tick();
    rig.engine.take_events();

    rig.engine.play("/music/missing.mp3", 0.0);

    assert_eq!(
        rig.engine.take_events(),
        vec![PlaybackEvent::CouldNotPlay {
            path: "/music/missing.mp3".into(),
            reason: OpenError::Missing
        }]
    );
    assert!(rig.engine.is_playing());
    assert_eq!(rig.engine.position_secs(), Some(20.0));
}

#[test]
fn a_lost_output_pauses_at_the_position_and_is_reported() {
    let mut rig = rig(360);
    rig.engine.play("/music/long.mp3", 40.0);
    rig.engine.tick();
    rig.engine.take_events();

    rig.output.unplug();
    rig.engine.tick();

    assert!(!rig.engine.is_playing());
    assert_eq!(rig.engine.position_secs(), Some(40.0));
    assert!(matches!(
        rig.engine.take_events().as_slice(),
        [PlaybackEvent::OutputLost { .. }]
    ));
}

#[test]
fn playing_again_uses_the_output_that_is_there_now() {
    let mut rig = rig(360);
    rig.engine.play("/music/long.mp3", 40.0);
    rig.engine.tick();
    rig.output.unplug();
    rig.engine.tick();
    rig.output.plug_in();
    rig.engine.take_events();

    rig.engine.resume();

    assert!(rig.engine.is_playing());
    assert_eq!(rig.engine.take_events(), vec![PlaybackEvent::Resumed]);
}

#[test]
fn with_no_output_a_song_is_not_started_and_the_app_carries_on() {
    let mut rig = rig(360);
    rig.output.unplug();

    rig.engine.play("/music/long.mp3", 0.0);

    assert!(!rig.engine.is_playing());
    assert!(matches!(
        rig.engine.take_events().as_slice(),
        [PlaybackEvent::OutputLost { .. }]
    ));
}

#[test]
fn choosing_another_output_carries_on_from_the_same_point() {
    let mut rig = rig(360);
    rig.engine.play("/music/long.mp3", 90.0);
    rig.engine.tick();
    rig.engine.take_events();

    rig.engine.choose_output(Some("Scarlett 2i2".into()));
    rig.engine.tick();

    assert_eq!(rig.engine.position_secs(), Some(90.0));
    assert!(rig.engine.is_playing());
    assert_eq!(
        rig.engine.take_events(),
        [
            PlaybackEvent::PlayingThrough(OutputInUse {
                name: "Scarlett 2i2".into(),
                stands_in: false,
            }),
            PlaybackEvent::Position { secs: 90.0 },
        ]
    );
}

#[test]
fn choosing_an_output_while_paused_stays_paused() {
    let mut rig = rig(360);
    rig.engine.play("/music/long.mp3", 30.0);
    rig.engine.pause();

    rig.engine.choose_output(Some("Scarlett 2i2".into()));

    assert!(!rig.engine.is_playing());
    assert_eq!(rig.engine.position_secs(), Some(30.0));
}

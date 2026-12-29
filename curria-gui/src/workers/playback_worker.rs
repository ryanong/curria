use std::thread;
use std::time::{Duration, Instant};

use curria::infra::config::{SoundConfig, Volume};

use super::events::Event;
use crate::playback::{DeviceOutput, Engine, FileSongs};

const POSITION_EVERY: Duration = Duration::from_millis(100);

const TICK: Duration = Duration::from_millis(20);

pub enum PlaybackCommand {
    Play {
        path: String,
        from_secs: f64,
    },
    Pause,
    Resume,
    Seek {
        secs: f64,
    },
    Stop,
    /// Play through the output named, or the system default for `None`.
    ChooseOutput(Option<String>),
    ListOutputs,
    SetVolume(Volume),
}

pub struct PlaybackWorker {
    commands: flume::Sender<PlaybackCommand>,
}

impl PlaybackWorker {
    pub fn spawn(events: flume::Sender<Event>, sound: SoundConfig) -> Self {
        Self::spawn_with(events, move || {
            let output = DeviceOutput::choosing(sound.output);
            let mut engine = Engine::new(Box::new(FileSongs), Box::new(output));
            engine.set_volume(sound.volume);
            engine
        })
    }

    pub fn spawn_with(
        events: flume::Sender<Event>,
        make_engine: impl FnOnce() -> Engine + Send + 'static,
    ) -> Self {
        let (commands, inbox) = flume::unbounded();
        thread::Builder::new()
            .name("curria-playback".into())
            .spawn(move || serve(make_engine(), &inbox, &events))
            .expect("failed to spawn the playback worker");
        Self { commands }
    }

    pub fn send(&self, command: PlaybackCommand) {
        self.commands
            .send(command)
            .expect("the playback worker has stopped");
    }
}

fn serve(
    mut engine: Engine,
    inbox: &flume::Receiver<PlaybackCommand>,
    events: &flume::Sender<Event>,
) {
    engine.warm_up();
    let mut last_position = Instant::now();
    loop {
        match inbox.recv_timeout(TICK) {
            Ok(command) => obey(&mut engine, command),
            Err(flume::RecvTimeoutError::Timeout) => {}
            Err(flume::RecvTimeoutError::Disconnected) => return,
        }
        engine.tick();
        if engine.is_playing() && last_position.elapsed() >= POSITION_EVERY {
            last_position = Instant::now();
            report_position(&mut engine, events);
        }
        for event in engine.take_events() {
            if events.send(Event::Playback(event)).is_err() {
                return;
            }
        }
    }
}

fn obey(engine: &mut Engine, command: PlaybackCommand) {
    match command {
        PlaybackCommand::Play { path, from_secs } => engine.play(&path, from_secs),
        PlaybackCommand::Pause => engine.pause(),
        PlaybackCommand::Resume => engine.resume(),
        PlaybackCommand::Seek { secs } => engine.seek(secs),
        PlaybackCommand::Stop => engine.stop(),
        PlaybackCommand::ChooseOutput(name) => engine.choose_output(name),
        PlaybackCommand::ListOutputs => engine.list_outputs(DeviceOutput::names()),
        PlaybackCommand::SetVolume(volume) => engine.set_volume(volume),
    }
}

fn report_position(engine: &mut Engine, events: &flume::Sender<Event>) {
    if let Some(secs) = engine.position_secs() {
        let _ = events.send(Event::Playback(crate::playback::PlaybackEvent::Position {
            secs,
        }));
    }
}

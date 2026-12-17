use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::Instant;

use curria::{Library, Progress, TrainingError};
use flume::RecvTimeoutError;

use super::events::Event;
use super::update_schedule::{Update, UpdateSchedule, UpdateSignal, UpdateTiming};

/// Keeps the model in step with the user's ratings, on a thread that owns its
/// own library so a long job never holds an update up.
pub struct UpdateWorker {
    signals: flume::Sender<UpdateSignal>,
}

impl UpdateWorker {
    pub fn spawn(library: Library, events: flume::Sender<Event>, timing: UpdateTiming) -> Self {
        let (sender, inbox) = flume::unbounded();
        let schedule = Mutex::new(UpdateSchedule::new(timing, Instant::now()));
        let updater = Updater {
            library,
            events,
            signals: Signals { inbox, schedule },
        };
        thread::Builder::new()
            .name("curria-updates".into())
            .spawn(move || updater.serve())
            .expect("failed to spawn the update worker");
        Self { signals: sender }
    }

    pub fn send(&self, signal: UpdateSignal) {
        self.signals
            .send(signal)
            .expect("the update worker has stopped");
    }
}

/// Nothing listens for events any more: the app has closed.
struct AppGone;

struct Updater {
    library: Library,
    events: flume::Sender<Event>,
    signals: Signals,
}

impl Updater {
    fn serve(self) {
        while self.signals.wait().is_ok() {
            let due = self.signals.schedule().start_due(Instant::now());
            let Some(update) = due else { continue };
            if self.run(update).is_err() {
                return;
            }
        }
    }

    /// Run `update` and report how it ended. Fails once the app has gone.
    fn run(&self, update: Update) -> Result<(), AppGone> {
        match self.is_needed(update) {
            Ok(true) => {}
            Ok(false) => return Ok(()),
            Err(error) => return self.report(Event::UpdateFailed { error }),
        }

        self.report(Event::Updating {
            check: update.check(),
        })?;
        let progress = UpdateProgress {
            signals: &self.signals,
            update,
        };
        let outcome = match self.library.update_model().run(update.check(), &progress) {
            Ok(report) => Event::Updated {
                report: Box::new(report),
            },
            Err(TrainingError::Cancelled) => {
                self.signals.schedule().stopped(update);
                Event::UpdateStopped
            }
            Err(error) => Event::UpdateFailed {
                error: error.into(),
            },
        };
        self.report(outcome)
    }

    fn report(&self, event: Event) -> Result<(), AppGone> {
        self.events.send(event).map_err(|_| AppGone)
    }

    /// An idle check has nothing to measure unless ratings are newer than the
    /// last full check.
    fn is_needed(&self, update: Update) -> anyhow::Result<bool> {
        match update {
            Update::IdleCheck => self.library.assess_readiness().full_check_is_stale(),
            Update::AfterRatings | Update::RequestedCheck => Ok(true),
        }
    }
}

/// What the user does, and the schedule it feeds.
struct Signals {
    inbox: flume::Receiver<UpdateSignal>,
    schedule: Mutex<UpdateSchedule>,
}

impl Signals {
    /// Returns when a signal has arrived or an update is due. Fails once the
    /// app has gone.
    fn wait(&self) -> Result<(), RecvTimeoutError> {
        let next = self.schedule().next();
        let received = match next {
            Some((_, due_at)) => self.inbox.recv_deadline(due_at),
            None => self
                .inbox
                .recv()
                .map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(signal) => self.schedule().receive(signal, Instant::now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(gone) => return Err(gone),
        }
        Ok(())
    }

    fn should_stop(&self, running: Update) -> bool {
        let mut schedule = self.schedule();
        for signal in self.inbox.try_iter() {
            schedule.receive(signal, Instant::now());
        }
        schedule.interrupts(running) || self.inbox.is_disconnected()
    }

    fn schedule(&self) -> MutexGuard<'_, UpdateSchedule> {
        self.schedule.lock().expect("update schedule lock poisoned")
    }
}

/// Lets an update hear what the user does while it runs.
struct UpdateProgress<'a> {
    signals: &'a Signals,
    update: Update,
}

impl Progress for UpdateProgress<'_> {
    fn is_cancelled(&self) -> bool {
        self.signals.should_stop(self.update)
    }
}

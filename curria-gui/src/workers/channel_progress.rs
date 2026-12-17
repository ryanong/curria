use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use curria::{Progress, UpdateProgress, UpdateStep};

use super::events::{Event, JobId, JobUpdate};

/// The most often a job reports advancing work, so a fast job cannot flood
/// the UI with events it would only redraw once per frame anyway.
const ADVANCE_INTERVAL: Duration = Duration::from_millis(50);

/// A cancellation request shared between the UI and one running job.
#[derive(Debug, Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Reports a job's progress as [`Event::JobProgress`] events.
pub struct ChannelProgress {
    job: JobId,
    events: flume::Sender<Event>,
    cancel: CancelFlag,
    completed_weight: AtomicU64,
    last_advance_sent: Mutex<Instant>,
}

impl ChannelProgress {
    pub fn new(job: JobId, events: flume::Sender<Event>, cancel: CancelFlag) -> Self {
        Self {
            job,
            events,
            cancel,
            completed_weight: AtomicU64::new(0),
            last_advance_sent: Mutex::new(Instant::now() - ADVANCE_INTERVAL),
        }
    }

    fn report(&self, update: JobUpdate) {
        // A closed channel means the UI has gone; the job finishes unheard.
        let _ = self.events.send(Event::JobProgress {
            job: self.job,
            update,
        });
    }

    fn advance_is_due(&self) -> bool {
        let mut last_sent = self
            .last_advance_sent
            .lock()
            .expect("progress lock poisoned");
        if last_sent.elapsed() < ADVANCE_INTERVAL {
            return false;
        }
        *last_sent = Instant::now();
        true
    }
}

impl Progress for ChannelProgress {
    fn start(&self, total_weight: u64) {
        self.completed_weight.store(0, Ordering::Relaxed);
        self.report(JobUpdate::Started { total_weight });
    }

    fn advance(&self, weight: u64) {
        let completed_weight = self.completed_weight.fetch_add(weight, Ordering::Relaxed) + weight;
        if self.advance_is_due() {
            self.report(JobUpdate::Advanced { completed_weight });
        }
    }

    fn note(&self, message: &str) {
        self.report(JobUpdate::Note(message.to_string()));
    }

    fn warn(&self, message: &str) {
        self.report(JobUpdate::Warning(message.to_string()));
    }

    fn error(&self, message: &str) {
        self.report(JobUpdate::Error(message.to_string()));
    }

    fn is_cancelled(&self) -> bool {
        self.cancel.is_cancelled()
    }
}

impl UpdateProgress for ChannelProgress {
    fn step(&self, step: UpdateStep) {
        self.report(JobUpdate::Step(step));
    }
}

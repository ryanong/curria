use std::time::{Duration, Instant};

use curria::UpdateStep;

use crate::workers::{CancelFlag, JobId, JobKind, JobUpdate};

/// The job in flight and how far it has got.
#[derive(Clone)]
pub struct RunningJob {
    pub id: JobId,
    pub kind: JobKind,
    pub cancel: CancelFlag,
    /// The step an update is at.
    pub step: Option<UpdateStep>,
    pub total_weight: u64,
    pub completed_weight: u64,
    /// When the current step reported its size: where its pace is timed from.
    step_started: Option<Instant>,
    pub note: Option<String>,
    pub warnings: Vec<String>,
}

impl RunningJob {
    pub fn new(id: JobId, kind: JobKind) -> Self {
        Self {
            id,
            kind,
            cancel: CancelFlag::default(),
            step: None,
            total_weight: 0,
            completed_weight: 0,
            step_started: None,
            note: None,
            warnings: Vec::new(),
        }
    }

    /// Completed fraction, or `None` before the job reports its size.
    pub fn fraction(&self) -> Option<f32> {
        (self.total_weight > 0).then(|| self.completed_weight as f32 / self.total_weight as f32)
    }

    /// Roughly how long the current step has left at its pace so far, once
    /// it is far enough along to judge.
    pub fn time_left(&self, now: Instant) -> Option<Duration> {
        let fraction = f64::from(self.fraction()?);
        let elapsed = now.duration_since(self.step_started?);
        let judged = fraction >= MIN_FRACTION_TO_JUDGE && elapsed >= MIN_TIME_TO_JUDGE;
        judged.then(|| elapsed.mul_f64((1.0 - fraction) / fraction))
    }

    pub fn record(&mut self, update: JobUpdate) {
        self.record_at(update, Instant::now());
    }

    pub fn record_at(&mut self, update: JobUpdate, now: Instant) {
        match update {
            JobUpdate::Step(step) => {
                self.step = Some(step);
                self.total_weight = 0;
                self.completed_weight = 0;
                self.step_started = None;
                self.note = None;
            }
            JobUpdate::Started { total_weight } => {
                self.total_weight = total_weight;
                self.step_started = Some(now);
            }
            JobUpdate::Advanced { completed_weight } => self.completed_weight = completed_weight,
            JobUpdate::Note(note) => self.note = Some(note),
            JobUpdate::Warning(warning) | JobUpdate::Error(warning) => self.warnings.push(warning),
        }
    }
}

const MIN_FRACTION_TO_JUDGE: f64 = 0.02;
const MIN_TIME_TO_JUDGE: Duration = Duration::from_secs(5);

/// A time left in plain words: "about 6 minutes left".
pub fn time_left_words(left: Duration) -> String {
    format!("{} left", roughly(left))
}

/// A length of time in plain words: "about 6 minutes".
pub fn roughly(length: Duration) -> String {
    let minutes = (length.as_secs_f64() / 60.0).round() as u64;
    match minutes {
        0 => "less than a minute".to_string(),
        1 => "about a minute".to_string(),
        2..90 => format!("about {minutes} minutes"),
        _ => {
            let hours = (minutes as f64 / 60.0).round() as u64;
            format!("about {hours} hours")
        }
    }
}

/// What a running job is doing, in plain words.
pub fn job_name(kind: &JobKind) -> &'static str {
    match kind {
        JobKind::Update => "Updating your library",
        JobKind::Sync => "Reading your music library",
        JobKind::Approve(_) => "Changing your music library",
        JobKind::BackUp => "Backing up the library",
        JobKind::Restore(_) => "Restoring the library",
        JobKind::DeleteLibrary => "Deleting the library",
        JobKind::DeleteModels => "Deleting the listening model",
    }
}

/// Only reading and updating stop cleanly between units of work. Stopping
/// a write halfway would leave a playlist with some of its songs; the
/// library's upkeep is quick and is not left half done.
pub fn can_stop(kind: &JobKind) -> bool {
    matches!(kind, JobKind::Update | JobKind::Sync)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_step_starts_its_own_progress() {
        let mut job = RunningJob::new(JobId(1), JobKind::Update);
        job.record(JobUpdate::Step(UpdateStep::Listen));
        job.record(JobUpdate::Started { total_weight: 10 });
        job.record(JobUpdate::Advanced {
            completed_weight: 5,
        });

        job.record(JobUpdate::Step(UpdateStep::Learn));

        assert_eq!(job.step, Some(UpdateStep::Learn));
        assert_eq!(job.fraction(), None);
    }

    fn listening_job(started: Instant) -> RunningJob {
        let mut job = RunningJob::new(JobId(1), JobKind::Update);
        job.record_at(JobUpdate::Step(UpdateStep::Listen), started);
        job.record_at(JobUpdate::Started { total_weight: 100 }, started);
        job
    }

    #[test]
    fn time_left_follows_the_steps_pace() {
        let started = Instant::now();
        let mut job = listening_job(started);

        job.record_at(
            JobUpdate::Advanced {
                completed_weight: 25,
            },
            started,
        );

        let two_minutes_on = started + Duration::from_secs(120);
        assert_eq!(
            job.time_left(two_minutes_on),
            Some(Duration::from_secs(360))
        );
    }

    #[test]
    fn no_time_left_is_shown_just_after_a_step_starts() {
        let started = Instant::now();
        let mut job = listening_job(started);

        job.record_at(
            JobUpdate::Advanced {
                completed_weight: 25,
            },
            started,
        );

        assert_eq!(job.time_left(started + Duration::from_secs(1)), None);
    }

    #[test]
    fn time_left_is_said_in_minutes_then_hours() {
        assert_eq!(
            time_left_words(Duration::from_secs(20)),
            "less than a minute left"
        );
        assert_eq!(
            time_left_words(Duration::from_secs(360)),
            "about 6 minutes left"
        );
        assert_eq!(
            time_left_words(Duration::from_secs(3 * 3600)),
            "about 3 hours left"
        );
    }
}

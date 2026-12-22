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
            note: None,
            warnings: Vec::new(),
        }
    }

    /// Completed fraction, or `None` before the job reports its size.
    pub fn fraction(&self) -> Option<f32> {
        (self.total_weight > 0).then(|| self.completed_weight as f32 / self.total_weight as f32)
    }

    pub fn record(&mut self, update: JobUpdate) {
        match update {
            JobUpdate::Step(step) => {
                self.step = Some(step);
                self.total_weight = 0;
                self.completed_weight = 0;
                self.note = None;
            }
            JobUpdate::Started { total_weight } => self.total_weight = total_weight,
            JobUpdate::Advanced { completed_weight } => self.completed_weight = completed_weight,
            JobUpdate::Note(note) => self.note = Some(note),
            JobUpdate::Warning(warning) | JobUpdate::Error(warning) => self.warnings.push(warning),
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
        JobKind::DeleteModels => "Deleting the models",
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
}

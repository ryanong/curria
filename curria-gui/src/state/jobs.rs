//! Starting, stopping and finishing jobs, one at a time.

use super::{LibraryState, RunningJob};
use crate::workers::{JobCommand, JobId, JobKind};

impl LibraryState {
    pub fn running_job(&self) -> Option<&RunningJob> {
        self.running_job.as_ref()
    }

    /// Show `job` as running without starting any work, for drawing the
    /// progress in screenshots.
    #[doc(hidden)]
    pub fn show_made_up_job(&mut self, job: RunningJob) {
        self.running_job = Some(job);
    }

    /// Start a job unless one is already running; jobs run one at a time.
    pub(super) fn start_job(&mut self, kind: JobKind) {
        if self.running_job.is_some() {
            return;
        }
        let job = RunningJob::new(JobId(self.take_id()), kind.clone());
        self.jobs.send(JobCommand {
            job: job.id,
            kind,
            cancel: job.cancel.clone(),
        });
        self.running_job = Some(job);
    }

    pub fn cancel_job(&self) {
        if let Some(job) = &self.running_job {
            job.cancel.cancel();
        }
    }

    /// A job may have changed any track or playlist, so both are fetched again.
    pub(super) fn end_job(&mut self) {
        self.keep_warnings();
        self.running_job = None;
        self.refresh_after_catalog_change();
        self.refresh_readiness();
        self.refresh_sources();
        self.reread_sounds();
        self.sync_if_wanted();
    }
}

use std::thread;

use anyhow::Result;
use curria::backups::Backup;
use curria::{ChangeId, Library, LibraryUpdateReport};

use super::channel_progress::{CancelFlag, ChannelProgress};
use super::events::{Event, JobId, JobReport};
use super::keep_awake::KeepAwake;

/// A long-running operation for the job worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobKind {
    /// Bring the whole library up to date.
    Update,
    /// Read the home alone, for a playlist that was just chosen to teach a tag.
    Sync,
    /// Write these waiting changes to the home. Being a job, it never runs at
    /// the same time as anything that reads the home.
    Approve(Vec<ChangeId>),
    BackUp,
    /// Copy this backup into the library, after backing the library up.
    Restore(Backup),
    /// Empty the library, after backing it up.
    DeleteLibrary,
    DeleteModels,
}

pub struct JobCommand {
    pub job: JobId,
    pub kind: JobKind,
    /// Set by the UI to stop the job between units of work.
    pub cancel: CancelFlag,
}

/// Brings the whole library up to date.
pub type RunUpdate = fn(&Library, &ChannelProgress) -> Result<LibraryUpdateReport>;

/// Runs long jobs one at a time on a thread that owns its own library,
/// reporting progress as they go and ending each with one terminal event.
pub struct JobWorker {
    commands: flume::Sender<JobCommand>,
}

impl JobWorker {
    pub fn spawn(library: Library, events: flume::Sender<Event>) -> Self {
        Self::spawn_with(library, events, |library, progress| {
            library.update().run(progress)
        })
    }

    /// `update` lets a test update without loading the listening model.
    pub fn spawn_with(library: Library, events: flume::Sender<Event>, update: RunUpdate) -> Self {
        let (commands, inbox) = flume::unbounded();
        thread::Builder::new()
            .name("curria-jobs".into())
            .spawn(move || serve(&library, &inbox, &events, update))
            .expect("failed to spawn the job worker");
        Self { commands }
    }

    pub fn send(&self, command: JobCommand) {
        self.commands
            .send(command)
            .expect("the job worker has stopped");
    }
}

fn serve(
    library: &Library,
    inbox: &flume::Receiver<JobCommand>,
    events: &flume::Sender<Event>,
    update: RunUpdate,
) {
    for JobCommand { job, kind, cancel } in inbox.iter() {
        let progress = ChannelProgress::new(job, events.clone(), cancel.clone());
        let awake = KeepAwake::start();
        let result = run(library, kind, &progress, update);
        drop(awake);
        if events.send(conclude(job, &cancel, result)).is_err() {
            return;
        }
    }
}

/// A job asked to stop is reported cancelled whether it stopped early with
/// a partial report or with an error, so the UI has one outcome to show.
fn conclude(job: JobId, cancel: &CancelFlag, result: Result<JobReport>) -> Event {
    if cancel.is_cancelled() {
        return Event::JobCancelled { job };
    }
    match result {
        Ok(report) => Event::JobFinished { job, report },
        Err(error) => Event::JobFailed { job, error },
    }
}

fn run(
    library: &Library,
    kind: JobKind,
    progress: &ChannelProgress,
    update: RunUpdate,
) -> Result<JobReport> {
    Ok(match kind {
        JobKind::Update => JobReport::Updated(Box::new(update(library, progress)?)),
        JobKind::Sync => JobReport::Synced(library.sync().run()?),
        JobKind::Approve(changes) => JobReport::Approved(library.approve_changes().run(&changes)?),
        JobKind::BackUp => {
            JobReport::BackedUp(library.files()?.backups().back_up(library.db().conn())?)
        }
        JobKind::Restore(backup) => JobReport::Restored {
            safety: library.files()?.restore(&backup)?,
        },
        JobKind::DeleteLibrary => JobReport::LibraryDeleted {
            safety: library.files()?.delete()?,
        },
        JobKind::DeleteModels => {
            curria::delete_model_files()?;
            JobReport::ModelsDeleted
        }
    })
}

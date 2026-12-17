use std::thread;

use anyhow::Result;
use curria::embedding::encoder::{default_ingest_jobs, detect_device};
use curria::features::analyze_tracks::default_analyze_jobs;
use curria::{ClassifyOptions, IngestReport, Library, Progress, TrainOptions};

use super::channel_progress::{CancelFlag, ChannelProgress};
use super::events::{Event, JobId, JobReport};

/// A long-running operation for the job worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    Sync,
    Ingest { reprocess: bool },
    Analyze { reprocess: bool },
    Train,
    Classify { reclassify_all: bool },
}

pub struct JobCommand {
    pub job: JobId,
    pub kind: JobKind,
    /// Set by the UI to stop the job between units of work.
    pub cancel: CancelFlag,
}

/// Runs long jobs one at a time on a thread that owns its own library,
/// reporting progress as they go and ending each with one terminal event.
pub struct JobWorker {
    commands: flume::Sender<JobCommand>,
}

impl JobWorker {
    pub fn spawn(library: Library, events: flume::Sender<Event>) -> Self {
        let (commands, inbox) = flume::unbounded();
        thread::Builder::new()
            .name("curria-jobs".into())
            .spawn(move || serve(&library, &inbox, &events))
            .expect("failed to spawn the job worker");
        Self { commands }
    }

    pub fn send(&self, command: JobCommand) {
        self.commands
            .send(command)
            .expect("the job worker has stopped");
    }
}

fn serve(library: &Library, inbox: &flume::Receiver<JobCommand>, events: &flume::Sender<Event>) {
    for JobCommand { job, kind, cancel } in inbox.iter() {
        let progress = ChannelProgress::new(job, events.clone(), cancel.clone());
        let result = run(library, kind, &progress);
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

fn run(library: &Library, kind: JobKind, progress: &ChannelProgress) -> Result<JobReport> {
    match kind {
        JobKind::Sync => Ok(JobReport::Synced(library.sync().run()?)),
        JobKind::Ingest { reprocess } => {
            Ok(JobReport::Ingested(ingest(library, reprocess, progress)?))
        }
        JobKind::Analyze { reprocess } => {
            let analyze = library.analyze();
            let plan = analyze.plan(reprocess)?;
            Ok(JobReport::Analyzed(analyze.run(
                &plan,
                default_analyze_jobs(),
                progress,
            )?))
        }
        JobKind::Train => {
            let outcome = library.train().run(&TrainOptions::default(), progress)?;
            Ok(JobReport::Trained(Box::new(outcome)))
        }
        JobKind::Classify { reclassify_all } => {
            let options = ClassifyOptions {
                reclassify_all,
                ..ClassifyOptions::default()
            };
            Ok(JobReport::Classified(
                library.classify().run(&options, &detect_device()?)?,
            ))
        }
    }
}

fn ingest(library: &Library, reprocess: bool, progress: &ChannelProgress) -> Result<IngestReport> {
    let ingest = library.ingest();
    let plan = ingest.plan(reprocess)?;
    if let Some(upgrade) = &plan.upgrade {
        progress.warn(&format!(
            "{} track(s) were embedded under an older analyzer and will be recomputed. \
             Back up the database first: there is no way back to the old schema.",
            upgrade.stale_tracks
        ));
    }
    if let Some(top_up) = &plan.muq_top_up {
        progress.warn(&format!(
            "{} track(s) need a MuQ embedding: {:.1} hours of audio to process once.",
            top_up.tracks,
            top_up.audio_secs / 3600.0
        ));
    }
    ingest.run(&plan, &detect_device()?, default_ingest_jobs(), progress)
}

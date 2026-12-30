//! Bring the library up to date: read the home, listen to new songs, learn
//! from the user's tags and suggest tags, skipping what has nothing to do.
//! Listening waits until the model files are on this computer.
//! Each step saves its own work, so a stopped update is continued by the next.

use anyhow::Result;

use crate::catalog::home::HomeRepository;
use crate::catalog::sync_library::{SyncLibrary, SyncReport};
use crate::catalog::unreadable_song::UnreadableSong;
use crate::embedding::model_files;
use crate::embedding::text_encoder::TextEncoder;
use crate::infra::db::Db;
use crate::infra::progress::{NoProgress, Progress};
use crate::modeling::classify_tracks::{ClassifyOptions, ClassifyReport, ClassifyTracks};
use crate::modeling::device::detect_device;
use crate::modeling::errors::TrainingError;
use crate::modeling::readiness::ReadinessBar;
use crate::modeling::train_model::{TrainModel, TrainOptions, TrainOutcome};
use crate::song_identity::{MatchReport, MatchSongs};
use crate::song_tempo::MeasureTempo;
use crate::sound_tags::membership::{MembershipChange, SoundTags};
use crate::updating::listen_to_songs::{ListenReport, ListenToSongs, Listener};
use crate::updating::pending_steps::PendingSteps;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UpdateStep {
    ReadHome,
    Listen,
    Learn,
    Suggest,
}

impl UpdateStep {
    /// Every step, in the order an update takes them.
    pub const ALL: [UpdateStep; 4] = [Self::ReadHome, Self::Listen, Self::Learn, Self::Suggest];
}

/// Receives an update's progress, and which step it is for.
pub trait UpdateProgress: Progress {
    /// `step` is starting. The weights reported from here on are its own.
    fn step(&self, _step: UpdateStep) {}
}

impl UpdateProgress for NoProgress {}

/// What each step did, or `None` for one that was skipped or not reached.
#[derive(Default)]
pub struct LibraryUpdateReport {
    pub read: Option<SyncReport>,
    pub listened: Option<ListenReport>,
    /// Sound tags that new songs joined once heard.
    pub sound_tag_changes: Vec<MembershipChange>,
    /// Missing songs recognised among the new ones once these were heard.
    pub matched: Option<MatchReport>,
    pub learned: Option<TrainOutcome>,
    pub suggested: Option<ClassifyReport>,
    pub cancelled: bool,
    /// Songs this update could not read, with why.
    pub unreadable: Vec<UnreadableSong>,
}

pub struct UpdateLibrary<'a> {
    db: &'a Db,
    bar: ReadinessBar,
    listener: Box<dyn Listener + 'a>,
}

impl<'a> UpdateLibrary<'a> {
    pub fn new(db: &'a Db, bar: ReadinessBar) -> Self {
        Self {
            db,
            bar,
            listener: Box::new(ListenToSongs::new(db)),
        }
    }

    pub fn with_listener(self, listener: impl Listener + 'a) -> Self {
        Self {
            listener: Box::new(listener),
            ..self
        }
    }

    /// Take every step that has something to do. A step that fails ends the
    /// update, keeping what the steps before it did.
    pub fn run(&self, progress: &dyn UpdateProgress) -> Result<LibraryUpdateReport> {
        let mut report = LibraryUpdateReport::default();
        for step in UpdateStep::ALL {
            if progress.is_cancelled() {
                break;
            }
            if self.is_due(step)? {
                progress.step(step);
                self.take(step, &mut report, progress)?;
            }
        }
        report.cancelled = progress.is_cancelled();
        Ok(report)
    }

    fn is_due(&self, step: UpdateStep) -> Result<bool> {
        let pending = PendingSteps::new(self.db);
        match step {
            UpdateStep::ReadHome => self.has_sources(),
            UpdateStep::Listen => {
                Ok(!self.listener.waiting()?.is_empty() && model_files::all_present()?)
            }
            UpdateStep::Learn => pending.learning_is_due(),
            UpdateStep::Suggest => pending.suggesting_is_due(&self.listener.waiting()?),
        }
    }

    fn has_sources(&self) -> Result<bool> {
        Ok(HomeRepository::new(self.db.conn()).home()?.is_some())
    }

    fn take(
        &self,
        step: UpdateStep,
        report: &mut LibraryUpdateReport,
        progress: &dyn UpdateProgress,
    ) -> Result<()> {
        match step {
            UpdateStep::ReadHome => {
                let read = SyncLibrary::new(self.db).run()?;
                report
                    .unreadable
                    .extend(read.skipped.iter().map(UnreadableSong::from));
                report.read = Some(read);
                MeasureTempo::new(self.db).run()?;
            }
            UpdateStep::Listen => {
                report.listened = Some(self.listen(progress, report)?);
                report.matched = Some(MatchSongs::new(self.db).run()?);
                report.sound_tag_changes = self.refresh_sound_tags()?;
                MeasureTempo::new(self.db).run()?;
            }
            UpdateStep::Learn => report.learned = self.learn(progress)?,
            UpdateStep::Suggest => report.suggested = Some(self.suggest()?),
        }
        Ok(())
    }

    fn listen(
        &self,
        progress: &dyn UpdateProgress,
        report: &mut LibraryUpdateReport,
    ) -> Result<ListenReport> {
        let waiting = self.listener.waiting()?;
        let unreadable = self.listener.listen(progress)?;
        report.unreadable.extend(unreadable);
        let remaining = self.listener.waiting()?.len();
        Ok(ListenReport {
            heard: waiting.len().saturating_sub(remaining),
            remaining,
        })
    }

    /// Saved sound tags need their terms' embeddings, which are gone after the
    /// listening model changed.
    fn refresh_sound_tags(&self) -> Result<Vec<MembershipChange>> {
        let sound_tags = SoundTags::new(self.db);
        if sound_tags.saved()?.is_empty() {
            return Ok(Vec::new());
        }
        if sound_tags.needs_term_embeddings()? {
            let text_encoder = TextEncoder::load()?;
            sound_tags.cache_term_embeddings(&|text| text_encoder.encode_text(text))?;
        }
        sound_tags.refresh()
    }

    /// `None` when the user stopped it: an unfinished model is not kept.
    fn learn(&self, progress: &dyn UpdateProgress) -> Result<Option<TrainOutcome>> {
        match TrainModel::new(self.db, self.bar).run(&TrainOptions::default(), progress) {
            Ok(outcome) => Ok(Some(outcome)),
            Err(TrainingError::Cancelled) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn suggest(&self) -> Result<ClassifyReport> {
        let options = ClassifyOptions {
            reclassify_all: true,
            ..ClassifyOptions::default()
        };
        Ok(ClassifyTracks::new(self.db).run(&options, &detect_device()?)?)
    }
}

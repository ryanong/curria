//! Listen to songs: measure and embed every song that lacks either.

use anyhow::Result;
use std::collections::BTreeSet;
use std::path::Path;

use crate::catalog::unreadable_song::UnreadableSong;
use crate::catalog::{AudioSource, TrackId};
use crate::embedding::encoder::{default_ingest_jobs, detect_device};
use crate::embedding::ingest_plan::IngestPlan;
use crate::embedding::ingest_tracks::IngestTracks;
use crate::features::analyze_plan::AnalyzePlan;
use crate::features::analyze_tracks::{AnalyzeTracks, default_analyze_jobs};
use crate::infra::db::Db;
use crate::infra::progress::Progress;

/// What listening did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ListenReport {
    /// Songs that now have everything curria hears in them.
    pub heard: usize,
    /// Songs still to be listened to, because the run stopped or they could
    /// not be read.
    pub remaining: usize,
}

/// How an update listens to songs, so a test can listen without the models.
pub trait Listener {
    /// Songs whose file can be read and that are still to be listened to.
    fn waiting(&self) -> Result<BTreeSet<TrackId>>;

    /// Listen to every waiting song. Each is saved as it is finished, so a
    /// stopped run continues from where it was. Returns the songs whose file
    /// could not be read.
    fn listen(&self, progress: &dyn Progress) -> Result<Vec<UnreadableSong>>;
}

pub struct ListenToSongs<'a> {
    db: &'a Db,
}

impl<'a> ListenToSongs<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    fn analysis(&self) -> Result<AnalyzePlan> {
        let mut plan = AnalyzeTracks::new(self.db).plan(false)?;
        plan.tracks.retain(|track| can_be_read(&track.source));
        Ok(plan)
    }

    fn embedding(&self) -> Result<IngestPlan> {
        let mut plan = IngestTracks::new(self.db).plan(false)?;
        plan.tracks.retain(|track| can_be_read(&track.source));
        Ok(plan)
    }
}

impl Listener for ListenToSongs<'_> {
    fn waiting(&self) -> Result<BTreeSet<TrackId>> {
        let analysis = self.analysis()?;
        let embedding = self.embedding()?;
        Ok(analysis
            .tracks
            .iter()
            .map(|track| track.source.id)
            .chain(embedding.tracks.iter().map(|track| track.source.id))
            .collect())
    }

    /// Measuring is much the faster half, so it goes first: a run stopped
    /// while embedding has finished with every song it embedded.
    fn listen(&self, progress: &dyn Progress) -> Result<Vec<UnreadableSong>> {
        let analysis = self.analysis()?;
        let embedding = self.embedding()?;
        warn_of_upgrade(&embedding, progress);

        let total_secs = analysis.total_secs() + embedding.total_secs();
        progress.start(total_secs.round().max(1.0) as u64);
        let progress = WithinOneBar(progress);
        let mut unreadable = Vec::new();
        if !analysis.tracks.is_empty() {
            let report =
                AnalyzeTracks::new(self.db).run(&analysis, default_analyze_jobs(), &progress)?;
            unreadable.extend(report.unreadable);
        }
        if !embedding.tracks.is_empty() && !progress.is_cancelled() {
            let report = IngestTracks::new(self.db).run(
                &embedding,
                &detect_device()?,
                default_ingest_jobs(),
                &progress,
            )?;
            unreadable.extend(report.unreadable);
        }
        Ok(once_each(unreadable))
    }
}

/// A file both passes fail on is named once, with the first reason.
fn once_each(songs: Vec<UnreadableSong>) -> Vec<UnreadableSong> {
    let mut seen = std::collections::HashSet::new();
    songs
        .into_iter()
        .filter(|song| seen.insert(song.name.clone()))
        .collect()
}

fn can_be_read(source: &AudioSource) -> bool {
    Path::new(&source.path).exists()
}

fn warn_of_upgrade(plan: &IngestPlan, progress: &dyn Progress) {
    if let Some(upgrade) = &plan.upgrade {
        progress.warn(&format!(
            "curria now listens in a newer way, so {} songs it knew are heard again.",
            upgrade.stale_tracks
        ));
    }
}

/// Reports several runs as one piece of work, whose size was already given.
struct WithinOneBar<'a>(&'a dyn Progress);

impl Progress for WithinOneBar<'_> {
    fn advance(&self, weight: u64) {
        self.0.advance(weight);
    }

    fn note(&self, message: &str) {
        self.0.note(message);
    }

    fn warn(&self, message: &str) {
        self.0.warn(message);
    }

    fn error(&self, message: &str) {
        self.0.error(message);
    }

    fn is_cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

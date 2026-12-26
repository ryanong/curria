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

/// Work in analyzing a second of audio, and in embedding it. On a 10-core Mac
/// 1,000 songs took about 110 s to analyze and 1,000 s to embed.
const ANALYSIS_WORK_PER_SEC: u64 = 1;
const EMBEDDING_WORK_PER_SEC: u64 = 9;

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

        progress.start(total_work(analysis.total_secs(), embedding.total_secs()));
        let analyzing = WithinOneBar {
            progress,
            work_per_sec: ANALYSIS_WORK_PER_SEC,
        };
        let embedding_songs = WithinOneBar {
            progress,
            work_per_sec: EMBEDDING_WORK_PER_SEC,
        };
        let mut unreadable = Vec::new();
        if !analysis.tracks.is_empty() {
            let report =
                AnalyzeTracks::new(self.db).run(&analysis, default_analyze_jobs(), &analyzing)?;
            unreadable.extend(report.unreadable);
        }
        if !embedding.tracks.is_empty() && !progress.is_cancelled() {
            let report = IngestTracks::new(self.db).run(
                &embedding,
                &detect_device()?,
                default_ingest_jobs(),
                &embedding_songs,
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

fn total_work(analysis_secs: f64, embedding_secs: f64) -> u64 {
    let work = analysis_secs * ANALYSIS_WORK_PER_SEC as f64
        + embedding_secs * EMBEDDING_WORK_PER_SEC as f64;
    work.round().max(1.0) as u64
}

/// Reports one of several runs as its share of a single piece of work, whose
/// size was already given. The run itself reports seconds of audio.
struct WithinOneBar<'a> {
    progress: &'a dyn Progress,
    work_per_sec: u64,
}

impl Progress for WithinOneBar<'_> {
    fn advance(&self, audio_secs: u64) {
        self.progress.advance(audio_secs * self.work_per_sec);
    }

    fn note(&self, message: &str) {
        self.progress.note(message);
    }

    fn warn(&self, message: &str) {
        self.progress.warn(message);
    }

    fn error(&self, message: &str) {
        self.progress.error(message);
    }

    fn is_cancelled(&self) -> bool {
        self.progress.is_cancelled()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Default)]
    struct WorkDone(AtomicU64);

    impl Progress for WorkDone {
        fn advance(&self, weight: u64) {
            self.0.fetch_add(weight, Ordering::Relaxed);
        }
    }

    #[test]
    fn analyzing_every_song_is_a_tenth_of_the_work() {
        let done = WorkDone::default();
        let analyzing = WithinOneBar {
            progress: &done,
            work_per_sec: ANALYSIS_WORK_PER_SEC,
        };

        analyzing.advance(300);

        assert_eq!(done.0.into_inner() * 10, total_work(300.0, 300.0));
    }

    #[test]
    fn analyzing_and_embedding_every_song_is_all_of_the_work() {
        let done = WorkDone::default();
        let analyzing = WithinOneBar {
            progress: &done,
            work_per_sec: ANALYSIS_WORK_PER_SEC,
        };
        let embedding = WithinOneBar {
            progress: &done,
            work_per_sec: EMBEDDING_WORK_PER_SEC,
        };

        analyzing.advance(300);
        embedding.advance(300);

        assert_eq!(done.0.into_inner(), total_work(300.0, 300.0));
    }
}

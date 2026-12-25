//! Sync the catalog with the home library: read it, record its tracks,
//! mark the ones it no longer holds absent, and bring every training
//! playlist's label in step with the playlist. Genre differences with the
//! home wait for approval; the home is never written.

use anyhow::{Result, anyhow};
use std::collections::{HashMap, HashSet};

use crate::catalog::CatalogRepository;
use crate::catalog::genre_labels::confirm_genre_labels;
use crate::catalog::home::{HomeRepository, HomeSnapshot, HomeTrackId, ReadCounts, SkippedEntry};
use crate::catalog::home_genre_changes::queue_home_genre_changes;
use crate::catalog::repository::SyncOutcome;
use crate::catalog::rewrite_genres::{GenreWriteReport, RewriteGenres};
use crate::catalog::training_playlists::{TrainingPlaylistChange, reconcile_all};
use crate::catalog::watched_folders::{FolderRead, FolderResult, WatchedFolders, read_folders};
use crate::infra::db::Db;

/// What a sync did.
#[derive(Debug, Clone, Default)]
pub struct SyncReport {
    pub added: usize,
    /// Tracks already in the catalog, refreshed from the home.
    pub updated: usize,
    /// Tracks that were absent and are back.
    pub restored: usize,
    pub marked_absent: usize,
    /// Entries the home describes that were not read, with why.
    pub skipped: Vec<SkippedEntry>,
    pub playlists_read: usize,
    /// One entry per training playlist.
    pub training: Vec<TrainingPlaylistChange>,
    /// Labels given or raised because a genre token names the tag.
    pub genre_labels: usize,
    /// Songs whose genre in the home waits to be set to their file's.
    pub genre_changes_waiting: usize,
    /// Queued file genres written, or failed again, after the catalog synced.
    pub genre_writes: GenreWriteReport,
    /// One entry per watched folder.
    pub folders: Vec<FolderResult>,
}

impl SyncReport {
    /// What the read found, as the home's card shows it.
    pub fn found(&self) -> ReadCounts {
        let playlist_changes: usize = self
            .training
            .iter()
            .map(|change| change.joined + change.left)
            .sum();
        ReadCounts {
            new_songs: self.added + self.restored,
            retagged: self.genre_labels + playlist_changes,
            removed: self.marked_absent,
        }
    }
}

pub struct SyncLibrary<'a> {
    db: &'a Db,
}

impl<'a> SyncLibrary<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self) -> Result<SyncReport> {
        let location = HomeRepository::new(self.db.conn()).home()?;
        let watched = WatchedFolders::new(self.db.conn());
        let folders = watched.paths()?;
        if location.is_none() && folders.is_empty() && !watched.any_present()? {
            return Err(anyhow!(
                "No home library or folder yet. Add one before syncing."
            ));
        }
        let snapshot = match location {
            Some(location) => location.open()?.read()?,
            None => HomeSnapshot::default(),
        };
        let folder_reads = read_folders(&folders, &snapshot);
        let mut report = self.apply(&snapshot, &folder_reads)?;
        report.genre_writes = RewriteGenres::new(self.db).retry_queued()?;
        Ok(report)
    }

    /// Bring the catalog in step with `snapshot` and the watched folders, in
    /// one transaction.
    fn apply(&self, snapshot: &HomeSnapshot, folder_reads: &[FolderRead]) -> Result<SyncReport> {
        let tx = self.db.write_transaction()?;
        let catalog = CatalogRepository::new(&tx);
        let mut report = SyncReport {
            skipped: snapshot.skipped.clone(),
            playlists_read: snapshot.playlists.len(),
            folders: folder_reads.iter().map(FolderRead::result).collect(),
            ..Default::default()
        };

        let mut catalog_ids: HashMap<HomeTrackId, _> = HashMap::new();
        for track in &snapshot.tracks {
            let synced = catalog.sync_track(&track.id.0, &track.metadata)?;
            match synced.outcome {
                SyncOutcome::Added => report.added += 1,
                SyncOutcome::Matched => report.updated += 1,
                SyncOutcome::Restored => report.restored += 1,
            }
            catalog_ids.insert(track.id.clone(), synced.id);
        }
        let mut seen: HashSet<_> = catalog_ids.values().copied().collect();
        self.sync_folders(&tx, &catalog, folder_reads, &mut report, &mut seen)?;
        report.marked_absent = catalog.mark_absent_except(&seen)?;
        report.training = reconcile_all(&tx, snapshot, &catalog_ids)?;
        let genres = snapshot.tracks.iter().filter_map(|track| {
            let genre = track.metadata.genre.as_deref()?;
            Some((catalog_ids[&track.id], genre))
        });
        report.genre_labels = confirm_genre_labels(&tx, genres)?;
        report.genre_changes_waiting = queue_home_genre_changes(&tx, snapshot, &catalog_ids)?;
        HomeRepository::new(&tx).record_read(&report.found())?;

        tx.commit()?;
        Ok(report)
    }

    /// Record each folder's tracks. A folder that could not be read keeps
    /// its songs as they were.
    fn sync_folders(
        &self,
        conn: &rusqlite::Connection,
        catalog: &CatalogRepository,
        folder_reads: &[FolderRead],
        report: &mut SyncReport,
        seen: &mut HashSet<crate::catalog::TrackId>,
    ) -> Result<()> {
        let folders = WatchedFolders::new(conn);
        for read in folder_reads {
            let Some(tracks) = &read.tracks else {
                seen.extend(folders.present_tracks(&read.path)?);
                continue;
            };
            for track in tracks {
                let synced = catalog.sync_track(&track.id.0, &track.metadata)?;
                match synced.outcome {
                    SyncOutcome::Added => report.added += 1,
                    SyncOutcome::Matched => report.updated += 1,
                    SyncOutcome::Restored => report.restored += 1,
                }
                seen.insert(synced.id);
            }
        }
        Ok(())
    }
}

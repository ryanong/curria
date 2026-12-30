//! Write the waiting changes the user approves to the home. Each is checked
//! against the home as it is now. One that cannot be written stays in the
//! list with the reason, and does not hold up the others.

use anyhow::{Result, anyhow, bail};
use std::path::PathBuf;

use crate::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeRepository, HomeSnapshot, HomeTrackId, PartlyWritten,
    WriteReadiness,
};
use crate::catalog::waiting_changes::{ChangeId, HomeChange, WaitingChange, WaitingChanges};
use crate::catalog::write_to_home::{check_takes_tracks, split_by_presence};
use crate::catalog::{CatalogRepository, TrackId};
use crate::infra::db::Db;
use crate::song_tempo::{TempoRepository, WrittenBpm};

/// What approving did.
#[derive(Debug, Clone, Default)]
pub struct ApprovalReport {
    /// Where the home was copied before writing, when its kind needs that.
    pub backup: Option<PathBuf>,
    pub written: Vec<WrittenChange>,
    /// Approved changes that are still waiting, with why.
    pub kept: Vec<WaitingChange>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrittenChange {
    pub change: HomeChange,
    /// Songs that were left out because the home does not have them.
    pub left_out: Vec<String>,
}

pub struct ApproveChanges<'a> {
    db: &'a Db,
}

/// A change in the home's own terms, found to be possible.
struct CheckedChange {
    waiting: WaitingChange,
    tracks: Vec<HomeTrackId>,
    left_out: Vec<String>,
}

impl<'a> ApproveChanges<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Why nothing can be written to the home right now, if so.
    pub fn blocked_by(&self) -> Result<Option<String>> {
        let Some(location) = HomeRepository::new(self.db.conn()).home()? else {
            return Ok(None);
        };
        Ok(match location.open().map(|home| home.write_readiness()) {
            Ok(WriteReadiness::Ready) => None,
            Ok(WriteReadiness::Blocked(reason) | WriteReadiness::Unsupported(reason)) => {
                Some(reason)
            }
            Err(error) => Some(format!("{error:#}")),
        })
    }

    pub fn run(&self, approved: &[ChangeId]) -> Result<ApprovalReport> {
        let location = HomeRepository::new(self.db.conn()).home()?;
        let home = location
            .ok_or_else(|| anyhow!("Choose your music library first"))
            .and_then(|location| location.open());
        match home {
            Ok(mut home) => self.write_to(home.as_mut(), approved),
            Err(reason) => self.keep_all(self.waiting(approved)?, &reason),
        }
    }

    /// Write the `approved` changes to an already-open home.
    pub fn write_to(
        &self,
        home: &mut dyn HomeLibrary,
        approved: &[ChangeId],
    ) -> Result<ApprovalReport> {
        let changes = self.waiting(approved)?;
        let snapshot = match read_if_writable(home) {
            Ok(snapshot) => snapshot,
            Err(reason) => return self.keep_all(changes, &reason),
        };

        let mut report = ApprovalReport::default();
        let mut possible = Vec::new();
        for waiting in changes {
            match self.check(&waiting.change, &snapshot) {
                Ok((tracks, left_out)) => possible.push(CheckedChange {
                    waiting,
                    tracks,
                    left_out,
                }),
                Err(reason) => self.keep(&mut report, waiting, &reason)?,
            }
        }
        if possible.is_empty() {
            return Ok(report);
        }
        match home.back_up() {
            Ok(backup) => report.backup = backup,
            Err(reason) => {
                for change in possible {
                    self.keep(&mut report, change.waiting, &reason)?;
                }
                return Ok(report);
            }
        }
        for change in possible {
            self.write(home, change, &mut report)?;
        }
        Ok(report)
    }

    fn write(
        &self,
        home: &mut dyn HomeLibrary,
        change: CheckedChange,
        report: &mut ApprovalReport,
    ) -> Result<()> {
        match write_change(home, &change.waiting.change, &change.tracks) {
            Ok(()) => {
                if let HomeChange::SetBpm {
                    song,
                    bpm,
                    is_estimate,
                    ..
                } = &change.waiting.change
                {
                    let written = WrittenBpm {
                        bpm: f64::from(*bpm),
                        is_estimate: *is_estimate,
                    };
                    TempoRepository::new(self.db.conn()).record_written(*song, written)?;
                }
                WaitingChanges::new(self.db).discard(change.waiting.id)?;
                report.written.push(WrittenChange {
                    change: change.waiting.change,
                    left_out: change.left_out,
                });
                Ok(())
            }
            Err(reason) => self.keep(report, change.waiting, &reason),
        }
    }

    fn waiting(&self, approved: &[ChangeId]) -> Result<Vec<WaitingChange>> {
        let mut changes = WaitingChanges::new(self.db).list()?;
        changes.retain(|change| approved.contains(&change.id));
        Ok(changes)
    }

    /// The change's songs as the home knows them, and the names of those it
    /// does not have. Fails when the home cannot take the change.
    fn check(
        &self,
        change: &HomeChange,
        snapshot: &HomeSnapshot,
    ) -> Result<(Vec<HomeTrackId>, Vec<String>)> {
        let songs = match change {
            HomeChange::CreatePlaylist { songs, .. } => songs,
            HomeChange::AddToPlaylist {
                playlist,
                name,
                songs,
            } => {
                check_still_there(snapshot, playlist, name)?;
                check_takes_tracks(snapshot, playlist)?;
                songs
            }
            HomeChange::SetGenre { song, .. } => std::slice::from_ref(song),
            HomeChange::SetBpm { song, .. } => std::slice::from_ref(song),
        };
        let (tracks, left_out) = self.find_in_home(songs, snapshot)?;
        if tracks.is_empty() && !songs.is_empty() {
            bail!("None of its songs are in your music library");
        }
        if let HomeChange::SetBpm { replaces, .. } = change {
            check_bpm_unchanged(snapshot, &tracks, *replaces)?;
        }
        Ok((tracks, left_out))
    }

    fn find_in_home(
        &self,
        songs: &[TrackId],
        snapshot: &HomeSnapshot,
    ) -> Result<(Vec<HomeTrackId>, Vec<String>)> {
        let catalog = CatalogRepository::new(self.db.conn());
        let mut tracks = Vec::new();
        let mut left_out = Vec::new();
        for &song in songs {
            let home_id = catalog.home_track_id(song)?.map(HomeTrackId);
            let (held, _) = split_by_presence(snapshot, home_id.as_slice());
            if held.is_empty() {
                left_out.push(self.name_of(song)?);
            }
            tracks.extend(held);
        }
        Ok((tracks, left_out))
    }

    fn name_of(&self, song: TrackId) -> Result<String> {
        let track = CatalogRepository::new(self.db.conn()).track(song)?;
        Ok(match track {
            Some(track) => track.tags.title.unwrap_or(track.source.path),
            None => "a song curria no longer has".into(),
        })
    }

    fn keep_all(
        &self,
        changes: Vec<WaitingChange>,
        reason: &anyhow::Error,
    ) -> Result<ApprovalReport> {
        let mut report = ApprovalReport::default();
        for change in changes {
            self.keep(&mut report, change, reason)?;
        }
        Ok(report)
    }

    /// Once partly written, a change stays marked so whatever happens next.
    fn keep(
        &self,
        report: &mut ApprovalReport,
        change: WaitingChange,
        reason: &anyhow::Error,
    ) -> Result<()> {
        let changed_the_home = reason
            .downcast_ref::<PartlyWritten>()
            .is_some_and(PartlyWritten::changed_the_home);
        let kept = WaitingChange {
            problem: Some(format!("{reason:#}")),
            partly_written: change.partly_written || changed_the_home,
            ..change
        };
        WaitingChanges::new(self.db).record_problem(&kept)?;
        report.kept.push(kept);
        Ok(())
    }
}

fn read_if_writable(home: &dyn HomeLibrary) -> Result<HomeSnapshot> {
    match home.write_readiness() {
        WriteReadiness::Ready => home.read(),
        WriteReadiness::Blocked(reason) | WriteReadiness::Unsupported(reason) => bail!(reason),
    }
}

fn check_still_there(snapshot: &HomeSnapshot, playlist: &HomePlaylistId, name: &str) -> Result<()> {
    if !snapshot.playlists.iter().any(|node| &node.id == playlist) {
        bail!("The playlist {name} is no longer in your music library");
    }
    Ok(())
}

/// A song is left alone if its BPM has changed since the change was queued: it
/// should have none, or the one curria wrote that this change `replaces`.
fn check_bpm_unchanged(
    snapshot: &HomeSnapshot,
    tracks: &[HomeTrackId],
    replaces: Option<u32>,
) -> Result<()> {
    let expected = replaces.map(f64::from);
    let changed = snapshot
        .tracks
        .iter()
        .filter(|track| tracks.contains(&track.id))
        .map(|track| track.metadata.bpm.filter(|bpm| *bpm > 0.0))
        .find(|bpm| *bpm != expected);
    match (changed, replaces) {
        (None, _) => Ok(()),
        (Some(Some(bpm)), None) => bail!("It already has {bpm:.0} BPM in your music library"),
        (Some(Some(bpm)), Some(wrote)) => {
            bail!("It has {bpm:.0} BPM in your music library now, not the {wrote} curria wrote")
        }
        (Some(None), _) => bail!("It no longer has the BPM curria wrote in your music library"),
    }
}

fn write_change(
    home: &mut dyn HomeLibrary,
    change: &HomeChange,
    tracks: &[HomeTrackId],
) -> Result<()> {
    match change {
        HomeChange::CreatePlaylist { name, .. } => {
            home.create_playlist_of(None, name, tracks)?;
        }
        HomeChange::AddToPlaylist { playlist, .. } => home.add_all_to_playlist(playlist, tracks)?,
        HomeChange::SetGenre { genre, .. } => {
            for track in tracks {
                home.set_genre(track, genre)?;
            }
        }
        HomeChange::SetBpm { bpm, replaces, .. } => {
            for track in tracks {
                home.set_bpm(track, *bpm, *replaces)?;
            }
        }
    }
    Ok(())
}

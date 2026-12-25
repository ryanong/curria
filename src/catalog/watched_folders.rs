//! Folders the user watches besides the home library: which ones, and
//! reading their audio files as tracks. A watched-folder track's home ID is
//! `folder:` and its absolute path, which no home kind uses.

use anyhow::Result;
use rusqlite::{Connection, params};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::catalog::TrackId;
use crate::catalog::home::file_tags::{audio_files_under, read_file_tags};
use crate::catalog::home::lexical_path::normalize;
use crate::catalog::home::{HomeSnapshot, HomeTrack, HomeTrackId};

const ID_PREFIX: &str = "folder:";

/// A watched folder and how many songs it has now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchedFolder {
    pub path: String,
    pub songs: usize,
    /// Whether the folder is there to read, e.g. its drive is plugged in.
    pub found: bool,
}

/// What reading one folder found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderOutcome {
    Read {
        songs: usize,
    },
    /// The folder could not be read at all, e.g. its drive is unplugged.
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderResult {
    pub path: String,
    pub outcome: FolderOutcome,
}

/// One folder's read: its tracks, or that it could not be read.
pub struct FolderRead {
    pub path: String,
    pub tracks: Option<Vec<HomeTrack>>,
}

impl FolderRead {
    pub fn result(&self) -> FolderResult {
        let outcome = match &self.tracks {
            Some(tracks) => FolderOutcome::Read {
                songs: tracks.len(),
            },
            None => FolderOutcome::NotFound,
        };
        FolderResult {
            path: self.path.clone(),
            outcome,
        }
    }
}

pub struct WatchedFolders<'c> {
    conn: &'c Connection,
}

impl<'c> WatchedFolders<'c> {
    pub fn new(conn: &'c Connection) -> Self {
        Self { conn }
    }

    /// Watch `path`. Watching a folder twice changes nothing.
    pub fn add(&self, path: &Path) -> Result<String> {
        let path = normalize(path)?.to_string_lossy().into_owned();
        self.conn.execute(
            "INSERT OR IGNORE INTO watched_folders (path) VALUES (?1)",
            [&path],
        )?;
        Ok(path)
    }

    pub fn remove(&self, path: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM watched_folders WHERE path = ?1", [path])?;
        Ok(())
    }

    pub fn paths(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT path FROM watched_folders ORDER BY path")?;
        let paths = stmt
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(paths)
    }

    /// Every watched folder with the songs present from it.
    pub fn list(&self) -> Result<Vec<WatchedFolder>> {
        self.paths()?
            .into_iter()
            .map(|path| {
                let songs = self.present_tracks(&path)?.len();
                let found = Path::new(&path).is_dir();
                Ok(WatchedFolder { path, songs, found })
            })
            .collect()
    }

    /// Whether any song read from a folder, watched or not, is present.
    pub fn any_present(&self) -> Result<bool> {
        let present: bool = self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM tracks
             WHERE present_in_home = 1 AND substr(home_track_id, 1, length(?1)) = ?1)",
            [ID_PREFIX],
            |row| row.get(0),
        )?;
        Ok(present)
    }

    /// Tracks read from `path` that are present now.
    pub fn present_tracks(&self, path: &str) -> Result<Vec<TrackId>> {
        let prefix = format!("{ID_PREFIX}{path}/");
        let mut stmt = self.conn.prepare(
            "SELECT id FROM tracks
             WHERE present_in_home = 1 AND substr(home_track_id, 1, length(?1)) = ?1",
        )?;
        let ids = stmt
            .query_map(params![prefix], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }
}

/// Read every folder in `paths`, leaving out files the home already holds.
pub fn read_folders(paths: &[String], home: &HomeSnapshot) -> Vec<FolderRead> {
    let held: HashSet<PathBuf> = home
        .tracks
        .iter()
        .filter_map(|track| normalize(Path::new(&track.metadata.path)).ok())
        .collect();
    paths.iter().map(|path| read_folder(path, &held)).collect()
}

fn read_folder(path: &str, held: &HashSet<PathBuf>) -> FolderRead {
    let tracks = audio_files_under(Path::new(path)).ok().map(|files| {
        files
            .into_iter()
            .filter(|file| !held.contains(file))
            .map(|file| HomeTrack {
                id: HomeTrackId(format!("{ID_PREFIX}{}", file.to_string_lossy())),
                metadata: read_file_tags(&file),
            })
            .collect()
    });
    FolderRead {
        path: path.to_string(),
        tracks,
    }
}

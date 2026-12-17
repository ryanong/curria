//! Turn folder buckets into playlists: one `.m3u8` per label subdirectory,
//! written into a playlist-file home, so existing buckets can become
//! training playlists without moving a file.

use anyhow::{Result, anyhow, bail};
use std::path::{Path, PathBuf};

use crate::catalog::home::file_tags::is_audio_file;
use crate::catalog::home::lexical_path::normalize;
use crate::catalog::home::{HomeLocation, HomePlaylistId, HomeRepository, HomeTrackId};
use crate::catalog::write_to_home::{PlaylistWrite, apply};
use crate::infra::db::Db;

/// One playlist written: its label folder's name and how many tracks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderPlaylist {
    pub playlist: HomePlaylistId,
    pub tracks: usize,
}

pub struct PlaylistsFromFolders<'a> {
    db: &'a Db,
}

impl<'a> PlaylistsFromFolders<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self, buckets: &Path) -> Result<Vec<FolderPlaylist>> {
        let location = HomeRepository::new(self.db.conn())
            .home()?
            .ok_or_else(|| anyhow!("No home library chosen."))?;
        let HomeLocation::PlaylistFiles { music_dir, .. } = &location else {
            bail!("Folder buckets can only become playlists in a playlist-file home");
        };
        let music_root = normalize(music_dir)?;
        let buckets = normalize(buckets)?;
        if !buckets.starts_with(&music_root) {
            bail!(
                "{} is outside the home's music directory {}",
                buckets.display(),
                music_root.display()
            );
        }

        let folders = label_folders(&buckets)?;
        let mut home = location.open()?;
        let creates: Vec<_> = folders
            .iter()
            .map(|(name, _)| PlaylistWrite::CreatePlaylist {
                parent: None,
                name: name.clone(),
            })
            .collect();
        let created = apply(home.as_mut(), &creates)?.created;

        let mut adds = Vec::new();
        let mut written = Vec::new();
        for (playlist, (_, files)) in created.into_iter().zip(&folders) {
            for file in files {
                let id = file
                    .strip_prefix(&music_root)
                    .expect("under the music directory");
                adds.push(PlaylistWrite::AddTrack {
                    playlist: playlist.clone(),
                    track: track_id(id),
                });
            }
            written.push(FolderPlaylist {
                playlist,
                tracks: files.len(),
            });
        }
        apply(home.as_mut(), &adds)?;
        Ok(written)
    }
}

/// Each visible subdirectory and the audio files anywhere beneath it.
fn label_folders(dir: &Path) -> Result<Vec<(String, Vec<PathBuf>)>> {
    let mut folders = Vec::new();
    for path in sorted_children(dir)? {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if path.is_dir() && !name.starts_with('.') {
            folders.push((name, audio_files(&path)?));
        }
    }
    Ok(folders)
}

fn audio_files(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in sorted_children(dir)? {
        if path.is_dir() {
            files.extend(audio_files(&path)?);
        } else if is_audio_file(&path) {
            files.push(path);
        }
    }
    Ok(files)
}

fn sorted_children(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> = std::fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<std::io::Result<_>>()?;
    paths.sort();
    Ok(paths)
}

fn track_id(relative: &Path) -> HomeTrackId {
    let parts: Vec<_> = relative
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect();
    HomeTrackId(parts.join("/"))
}

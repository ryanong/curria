//! A home that is a music directory plus a directory of M3U playlists.
//! Subdirectories of the playlist directory are playlist folders; a track's
//! identity is its path relative to the music directory.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

use crate::catalog::home::file_tags::{is_audio_file, read_file_tags};
use crate::catalog::home::lexical_path::{normalize, relative_entry, relative_id};
use crate::catalog::home::m3u::{M3u, entry_path};
use crate::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeSnapshot, HomeTrack, HomeTrackId, PlaylistKind, PlaylistNode,
    SkipReason, SkippedEntry, WriteReadiness, ensure_writable, is_protected_file,
};

pub struct PlaylistFileHome {
    music_dir: PathBuf,
    playlist_dir: PathBuf,
}

impl PlaylistFileHome {
    pub fn new(music_dir: PathBuf, playlist_dir: PathBuf) -> Self {
        Self {
            music_dir,
            playlist_dir,
        }
    }

    fn music_root(&self) -> Result<PathBuf> {
        normalize(&self.music_dir)
    }

    fn playlist_root(&self) -> Result<PathBuf> {
        normalize(&self.playlist_dir)
    }

    fn read_tracks(&self, snapshot: &mut HomeSnapshot) -> Result<()> {
        let root = self.music_root()?;
        for file in audio_files_under(&root)? {
            let id = relative_id(&root, &file).expect("walked from root");
            snapshot.tracks.push(HomeTrack {
                id: HomeTrackId(id),
                metadata: read_file_tags(&file),
            });
        }
        Ok(())
    }

    fn read_playlists(
        &self,
        dir: &Path,
        parent: Option<&HomePlaylistId>,
        snapshot: &mut HomeSnapshot,
    ) -> Result<()> {
        for path in sorted_entries(dir)? {
            if path.is_dir() {
                let folder = self.folder_node(&path, parent)?;
                let id = folder.id.clone();
                snapshot.playlists.push(folder);
                self.read_playlists(&path, Some(&id), snapshot)?;
            } else if is_playlist_file(&path) {
                let playlist = self.playlist_node(&path, parent, snapshot)?;
                snapshot.playlists.push(playlist);
            }
        }
        Ok(())
    }

    fn folder_node(&self, path: &Path, parent: Option<&HomePlaylistId>) -> Result<PlaylistNode> {
        Ok(PlaylistNode {
            id: self.playlist_id(path)?,
            parent: parent.cloned(),
            name: file_name(path),
            kind: PlaylistKind::Folder,
            members: Vec::new(),
        })
    }

    fn playlist_node(
        &self,
        path: &Path,
        parent: Option<&HomePlaylistId>,
        snapshot: &mut HomeSnapshot,
    ) -> Result<PlaylistNode> {
        let id = self.playlist_id(path)?;
        let m3u = read_m3u(path, false)?;
        let members = self.resolve_members(path, &m3u, &mut snapshot.skipped)?;
        Ok(PlaylistNode {
            id,
            parent: parent.cloned(),
            name: path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            kind: PlaylistKind::Playlist,
            members,
        })
    }

    fn resolve_members(
        &self,
        playlist: &Path,
        m3u: &M3u,
        skipped: &mut Vec<SkippedEntry>,
    ) -> Result<Vec<HomeTrackId>> {
        let music_root = self.music_root()?;
        let playlist_dir = playlist.parent().expect("a playlist file has a directory");
        let mut members = Vec::new();
        for entry in m3u.entries() {
            let file = normalize(&playlist_dir.join(entry_path(entry)))?;
            match self.member_id(&music_root, &file) {
                Ok(id) => members.push(id),
                Err(reason) => skipped.push(SkippedEntry {
                    entry: format!("{}: {entry}", file_name(playlist)),
                    reason,
                }),
            }
        }
        Ok(members)
    }

    fn member_id(
        &self,
        music_root: &Path,
        file: &Path,
    ) -> std::result::Result<HomeTrackId, SkipReason> {
        if !file.is_file() {
            return Err(SkipReason::FileNotFound);
        }
        if is_protected_file(file) {
            return Err(SkipReason::Protected);
        }
        if !is_audio_file(file) {
            return Err(SkipReason::Unreadable(
                "not a supported audio file".to_string(),
            ));
        }
        relative_id(music_root, file)
            .map(HomeTrackId)
            .ok_or_else(|| SkipReason::Unreadable("outside the music directory".to_string()))
    }

    fn playlist_id(&self, path: &Path) -> Result<HomePlaylistId> {
        let root = self.playlist_root()?;
        let id = relative_id(&root, &normalize(path)?)
            .context("playlist outside the playlist directory")?;
        Ok(HomePlaylistId(id))
    }

    fn playlist_path(&self, id: &HomePlaylistId) -> Result<PathBuf> {
        Ok(self.playlist_root()?.join(&id.0))
    }

    fn child_path(&self, parent: Option<&HomePlaylistId>, name: &str) -> Result<PathBuf> {
        if name.is_empty() || name.contains('/') || name.starts_with('.') {
            bail!("'{name}' is not a usable playlist or folder name");
        }
        let dir = match parent {
            Some(folder) => self.playlist_path(folder)?,
            None => self.playlist_root()?,
        };
        if !dir.is_dir() {
            bail!(
                "No playlist folder '{}'",
                parent.map(|p| p.0.as_str()).unwrap_or("")
            );
        }
        Ok(dir.join(name))
    }

    fn track_file(&self, track: &HomeTrackId) -> Result<PathBuf> {
        let file = self.music_root()?.join(&track.0);
        if !file.is_file() {
            bail!("No track '{}' in the music directory", track.0);
        }
        Ok(file)
    }

    /// The text a new entry for `track` takes in `playlist`, matching the
    /// path style the playlist already uses.
    fn entry_for(&self, playlist: &Path, m3u: &M3u, track: &Path) -> String {
        if m3u.uses_absolute_entries() {
            return track.to_string_lossy().into_owned();
        }
        relative_entry(
            playlist.parent().expect("a playlist file has a directory"),
            track,
        )
    }
}

impl HomeLibrary for PlaylistFileHome {
    fn read(&self) -> Result<HomeSnapshot> {
        let mut snapshot = HomeSnapshot::default();
        self.read_tracks(&mut snapshot)?;
        self.read_playlists(&self.playlist_root()?, None, &mut snapshot)?;
        Ok(snapshot)
    }

    fn write_readiness(&self) -> WriteReadiness {
        match std::fs::metadata(&self.playlist_dir) {
            Ok(meta) if meta.is_dir() && !meta.permissions().readonly() => WriteReadiness::Ready,
            Ok(_) => WriteReadiness::Blocked("The playlist directory is read-only".to_string()),
            Err(_) => WriteReadiness::Blocked(format!(
                "The playlist directory {} does not exist",
                self.playlist_dir.display()
            )),
        }
    }

    fn back_up(&self) -> Result<Option<PathBuf>> {
        Ok(None)
    }

    fn add_to_playlist(&mut self, playlist: &HomePlaylistId, track: &HomeTrackId) -> Result<()> {
        ensure_writable(self)?;
        let path = self.playlist_path(playlist)?;
        if !is_playlist_file(&path) || !path.is_file() {
            bail!("No playlist '{}'", playlist.0);
        }
        let track_file = self.track_file(track)?;
        let mut m3u = read_m3u(&path, true).with_context(|| {
            format!(
                "Re-save '{}' as UTF-8 .m3u8 to let curria add to it",
                playlist.0
            )
        })?;
        let entry = self.entry_for(&path, &m3u, &track_file);
        m3u.append(&entry, Some(&extinf(&track_file)));
        write_atomically(&path, m3u.text())
    }

    fn create_playlist(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        self.create_playlist_of(parent, name, &[])
    }

    /// Writes the file once, so the playlist has all of its tracks or is not
    /// created.
    fn create_playlist_of(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
        tracks: &[HomeTrackId],
    ) -> Result<HomePlaylistId> {
        ensure_writable(self)?;
        let path = self.child_path(parent, &format!("{name}.m3u8"))?;
        if path.exists() {
            bail!("A playlist named '{name}' already exists there");
        }
        let mut m3u = M3u::new_extended();
        for track in tracks {
            let track_file = self.track_file(track)?;
            let entry = self.entry_for(&path, &m3u, &track_file);
            m3u.append(&entry, Some(&extinf(&track_file)));
        }
        write_atomically(&path, m3u.text())?;
        self.playlist_id(&path)
    }

    fn create_folder(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        ensure_writable(self)?;
        let path = self.child_path(parent, name)?;
        if path.exists() {
            bail!("A folder named '{name}' already exists there");
        }
        std::fs::create_dir(&path)
            .with_context(|| format!("Failed to create {}", path.display()))?;
        self.playlist_id(&path)
    }
}

fn audio_files_under(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for path in sorted_entries(dir)? {
        if path.is_dir() {
            files.extend(audio_files_under(&path)?);
        } else if is_audio_file(&path) {
            files.push(path);
        }
    }
    Ok(files)
}

fn sorted_entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut paths = std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read directory: {}", dir.display()))?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.retain(|path| !file_name(path).starts_with('.'));
    paths.sort();
    Ok(paths)
}

fn is_playlist_file(path: &Path) -> bool {
    matches!(extension(path).as_deref(), Some("m3u8" | "m3u"))
}

/// Read a playlist. Writing requires UTF-8 so existing lines are kept byte
/// for byte; reading also accepts a Latin-1 `.m3u`.
fn read_m3u(path: &Path, for_writing: bool) -> Result<M3u> {
    let bytes =
        std::fs::read(path).with_context(|| format!("Failed to read {}", path.display()))?;
    let utf8_only = for_writing || extension(path).as_deref() == Some("m3u8");
    M3u::decode(bytes, utf8_only).with_context(|| format!("Failed to decode {}", path.display()))
}

/// `#EXTINF` payload: whole seconds, then `artist - title` when known.
fn extinf(track: &Path) -> String {
    let tags = read_file_tags(track);
    let seconds = tags.duration_secs.map(|s| s.round() as i64).unwrap_or(-1);
    let title = tags.title.unwrap_or_else(|| {
        track
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    });
    match tags.artist {
        Some(artist) => format!("{seconds},{artist} - {title}"),
        None => format!("{seconds},{title}"),
    }
}

/// Write via a sibling temp file and rename, so a crash never leaves a
/// half-written playlist.
fn write_atomically(path: &Path, text: &str) -> Result<()> {
    let temp = path.with_extension("curria-tmp");
    std::fs::write(&temp, text).with_context(|| format!("Failed to write {}", temp.display()))?;
    std::fs::rename(&temp, path).with_context(|| format!("Failed to replace {}", path.display()))
}

fn extension(path: &Path) -> Option<String> {
    path.extension().map(|e| e.to_string_lossy().to_lowercase())
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

//! A Rekordbox 6/7 home, read and written through rbox's `master.db` access.
//! Writes are limited to playlist membership, creating playlists and
//! folders, and a track's genre; tracks, cues, grids, My Tags and analysis files are never touched.

use anyhow::{Context, Result, bail};
use rbox::masterdb::{DjmdContent, DjmdPlaylist, MasterDb, PlaylistType};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::catalog::home::file_tags::genre_preferring_file;
use crate::catalog::home::lexical_path::normalize;
use crate::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeSnapshot, HomeTrack, HomeTrackId, PartlyWritten, PlaylistKind,
    PlaylistNode, SkipReason, SkippedEntry, WriteReadiness, ensure_writable, is_protected_file,
};
use crate::catalog::track_metadata::TrackMetadata;

/// Backups kept per Rekordbox library; older ones are deleted.
const BACKUPS_KEPT: usize = 10;

/// Where Rekordbox installs its sampler presets (v7, v6).
const SAMPLER_DIRS: &[&str] = &["/rekordbox/sampler/", "/pioneerdj/sampler/"];

/// The `parent_id` Rekordbox gives top-level playlists.
const ROOT_PARENT: &str = "root";

pub struct RekordboxHome {
    master_db: PathBuf,
    backup_dir: PathBuf,
    db: MasterDb,
}

impl RekordboxHome {
    pub fn open(master_db: &Path, backup_dir: &Path) -> Result<Self> {
        let db = MasterDb::new(master_db)
            .with_context(|| format!("Failed to open Rekordbox library {}", master_db.display()))?;
        Ok(Self {
            master_db: master_db.to_path_buf(),
            backup_dir: backup_dir.to_path_buf(),
            db,
        })
    }

    fn read_tracks(&self, snapshot: &mut HomeSnapshot) -> Result<()> {
        let mut db = self.db.clone();
        let names = Names::load(&mut db)?;
        for content in db.get_contents()? {
            if is_sampler_or_deleted(&content) {
                continue;
            }
            match local_file(&content) {
                Ok(path) => snapshot.tracks.push(HomeTrack {
                    id: HomeTrackId(content.id.clone()),
                    metadata: names.metadata(&content, path),
                }),
                Err(reason) => snapshot.skipped.push(SkippedEntry {
                    entry: describe(&content),
                    reason,
                }),
            }
        }
        Ok(())
    }

    fn read_playlists(&self, tracks: &HashSet<&HomeTrackId>) -> Result<Vec<PlaylistNode>> {
        let db = self.db.clone();
        let mut nodes = Vec::new();
        for playlist in db.get_playlists()? {
            if playlist.rb_local_deleted != 0 {
                continue;
            }
            let kind = playlist_kind(&playlist);
            let members = match kind {
                PlaylistKind::Folder => Vec::new(),
                _ => db
                    .get_playlist_contents(&playlist.id)?
                    .into_iter()
                    .map(|content| HomeTrackId(content.id))
                    .filter(|id| tracks.contains(id))
                    .collect(),
            };
            nodes.push(PlaylistNode {
                id: HomePlaylistId(playlist.id.clone()),
                parent: (playlist.parent_id != ROOT_PARENT)
                    .then(|| HomePlaylistId(playlist.parent_id.clone())),
                name: playlist.name.clone(),
                kind,
                members,
            });
        }
        Ok(nodes)
    }

    /// rbox mirrors created playlists into `masterPlaylists6.xml` but ignores
    /// failures writing it; Rekordbox needs the entry, so check it is there.
    fn check_playlist_xml(&self, id: &str) -> Result<()> {
        let Some(xml_path) = self.db.playlist_xml_path() else {
            return Ok(());
        };
        let hex_id = format!(
            "{:X}",
            id.parse::<u64>()
                .context("Rekordbox playlist IDs are numeric")?
        );
        let xml = std::fs::read_to_string(&xml_path)?;
        if !xml.contains(&format!("Id=\"{hex_id}\"")) {
            bail!(
                "Rekordbox's {} was not updated for playlist {id}; restore the backup",
                xml_path.display()
            );
        }
        Ok(())
    }

    fn create_node(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
        folder: bool,
    ) -> Result<HomePlaylistId> {
        ensure_writable(self)?;
        let parent_id = parent.map(|p| p.0.clone());
        let created = if folder {
            self.db
                .create_playlist_folder(name.to_string(), parent_id, None)?
        } else {
            self.db
                .create_playlist(name.to_string(), parent_id, None, None, None)?
        };
        self.check_playlist_xml(&created.id)
            .map_err(PartlyWritten::only_created)?;
        Ok(HomePlaylistId(created.id))
    }

    fn prune_backups(&self) -> Result<()> {
        let mut backups: Vec<PathBuf> = std::fs::read_dir(&self.backup_dir)?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| {
                path.file_name()
                    .is_some_and(|n| n.to_string_lossy().starts_with("master-"))
            })
            .collect();
        backups.sort();
        let excess = backups.len().saturating_sub(BACKUPS_KEPT);
        for old in &backups[..excess] {
            std::fs::remove_file(old)?;
        }
        Ok(())
    }
}

impl HomeLibrary for RekordboxHome {
    fn read(&self) -> Result<HomeSnapshot> {
        let mut snapshot = HomeSnapshot::default();
        self.read_tracks(&mut snapshot)?;
        let ids: HashSet<&HomeTrackId> = snapshot.tracks.iter().map(|t| &t.id).collect();
        let playlists = self.read_playlists(&ids)?;
        snapshot.playlists = playlists;
        Ok(snapshot)
    }

    fn write_readiness(&self) -> WriteReadiness {
        if rbox::core::is_rekordbox_running() {
            return WriteReadiness::Blocked("Close Rekordbox".to_string());
        }
        WriteReadiness::Ready
    }

    fn back_up(&self) -> Result<Option<PathBuf>> {
        std::fs::create_dir_all(&self.backup_dir).with_context(|| {
            format!(
                "Failed to create backup directory {}",
                self.backup_dir.display()
            )
        })?;
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)?
            .as_millis();
        let backup = self.backup_dir.join(format!("master-{millis:015}.db"));
        std::fs::copy(&self.master_db, &backup).with_context(|| {
            format!(
                "Failed to back up Rekordbox library to {}",
                backup.display()
            )
        })?;
        self.prune_backups()?;
        Ok(Some(backup))
    }

    fn add_to_playlist(&mut self, playlist: &HomePlaylistId, track: &HomeTrackId) -> Result<()> {
        ensure_writable(self)?;
        self.db.create_playlist_song(&playlist.0, &track.0, None)?;
        Ok(())
    }

    fn set_genre(&mut self, track: &HomeTrackId, genre: &str) -> Result<()> {
        ensure_writable(self)?;
        self.db.update_content_genre(&track.0, genre)?;
        Ok(())
    }

    fn create_playlist(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        self.create_node(parent, name, false)
    }

    fn create_folder(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        self.create_node(parent, name, true)
    }
}

/// Cloud Library Sync lists, like smart lists, are Rekordbox's to fill:
/// readable, never written.
fn playlist_kind(playlist: &DjmdPlaylist) -> PlaylistKind {
    match playlist.attribute {
        PlaylistType::Folder => PlaylistKind::Folder,
        PlaylistType::List => PlaylistKind::Playlist,
        PlaylistType::SmartList | PlaylistType::CloudLibrarySync => PlaylistKind::Smart,
    }
}

/// Sampler presets and deleted rows live in `djmdContent` but are not part
/// of the DJ's collection.
fn is_sampler_or_deleted(content: &DjmdContent) -> bool {
    let in_sampler = content
        .folder_path
        .as_deref()
        .map(|path| path.replace('\\', "/").to_lowercase())
        .is_some_and(|path| SAMPLER_DIRS.iter().any(|dir| path.contains(dir)));
    in_sampler || content.rb_local_deleted != 0
}

fn local_file(content: &DjmdContent) -> std::result::Result<PathBuf, SkipReason> {
    let raw = content
        .folder_path
        .as_deref()
        .filter(|p| !p.is_empty())
        .ok_or(SkipReason::CloudOnly)?;
    let path = normalize(Path::new(raw)).map_err(|e| SkipReason::Unreadable(e.to_string()))?;
    if is_protected_file(&path) {
        return Err(SkipReason::Protected);
    }
    if path.is_file() {
        Ok(path)
    } else {
        Err(SkipReason::FileNotFound)
    }
}

fn describe(content: &DjmdContent) -> String {
    let name = content
        .title
        .as_deref()
        .or(content.file_name_l.as_deref())
        .unwrap_or("untitled");
    format!("{name} (Rekordbox content {})", content.id)
}

/// Rekordbox's lookup tables, by ID.
struct Names {
    artists: HashMap<String, String>,
    albums: HashMap<String, String>,
    genres: HashMap<String, String>,
    keys: HashMap<String, String>,
    colors: HashMap<String, String>,
}

impl Names {
    fn load(db: &mut MasterDb) -> Result<Self> {
        Ok(Self {
            artists: db
                .get_artists()?
                .into_iter()
                .map(|a| (a.id, a.name))
                .collect(),
            albums: db
                .get_albums()?
                .into_iter()
                .map(|a| (a.id, a.name))
                .collect(),
            genres: db
                .get_genres()?
                .into_iter()
                .map(|g| (g.id, g.name))
                .collect(),
            keys: db.get_keys()?.into_iter().map(|k| (k.id, k.name)).collect(),
            colors: db
                .get_colors()?
                .into_iter()
                .map(|c| (c.id, c.commnt))
                .collect(),
        })
    }

    /// Rekordbox's metadata for a track. BPM and key are Rekordbox's own
    /// analysis: tag-derived as far as the classifier is concerned.
    fn metadata(&self, content: &DjmdContent, path: PathBuf) -> TrackMetadata {
        let lookup = |table: &HashMap<String, String>, id: &Option<String>| {
            id.as_ref()
                .and_then(|id| table.get(id))
                .filter(|name| !name.is_empty())
                .cloned()
        };
        TrackMetadata {
            path: path.to_string_lossy().into_owned(),
            title: content.title.clone(),
            artist: lookup(&self.artists, &content.artist_id),
            album: lookup(&self.albums, &content.album_id),
            genre: genre_preferring_file(&path, lookup(&self.genres, &content.genre_id)),
            home_genre: Some(lookup(&self.genres, &content.genre_id).unwrap_or_default()),
            year: content.release_year.filter(|y| *y > 0),
            track_number: content
                .track_no
                .and_then(|n| i32::try_from(n).ok())
                .filter(|n| *n > 0),
            disc_number: content.disc_no.filter(|n| *n > 0),
            bpm: content.bpm.filter(|b| *b > 0).map(|b| b as f64 / 100.0),
            key: lookup(&self.keys, &content.key_id),
            rating: content.rating,
            duration_secs: content.length.filter(|l| *l > 0).map(f64::from),
            color_label: lookup(&self.colors, &content.color_id),
            play_count: content.dj_play_count,
            ..Default::default()
        }
    }
}

//! A Traktor home: its `collection.nml`. Writes are limited to the playlist
//! tree and a track's genre; everything else survives a write byte for byte.

mod collection;
mod collection_file;
pub mod location;
mod nml;
mod playlist_tree;
mod splice;

use anyhow::{Context, Result, bail};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::catalog::home::traktor::playlist_tree::PlaylistTree;
use crate::catalog::home::traktor::splice::Splice;
use crate::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeSnapshot, HomeTrackId, PartlyWritten, WriteReadiness,
    ensure_writable,
};

pub struct TraktorHome {
    collection_nml: PathBuf,
    backup_dir: PathBuf,
}

impl TraktorHome {
    pub fn new(collection_nml: &Path, backup_dir: &Path) -> Self {
        Self {
            collection_nml: collection_nml.to_path_buf(),
            backup_dir: backup_dir.to_path_buf(),
        }
    }

    fn read_file(&self) -> Result<Vec<u8>> {
        std::fs::read(&self.collection_nml).with_context(|| {
            format!(
                "Failed to read Traktor collection {}",
                self.collection_nml.display()
            )
        })
    }

    /// Reread the collection, change its playlist tree and replace the file.
    fn edit<T>(&self, change: impl FnOnce(&mut PlaylistTree) -> Result<T>) -> Result<T> {
        self.edit_section("PLAYLISTS", |playlists| {
            change(&mut PlaylistTree::new(playlists))
        })
    }

    /// Reread the collection, change one section of it and replace the file.
    fn edit_section<T>(
        &self,
        section: &str,
        change: impl FnOnce(&mut nml::Element) -> Result<T>,
    ) -> Result<T> {
        ensure_writable(self)?;
        let src = self.read_file()?;
        let mut splice = Splice::parse(&src, section)?;
        let result = change(&mut splice.element)?;
        collection_file::replace_atomically(&self.collection_nml, &splice.to_bytes())?;
        Ok(result)
    }

    fn ensure_local_tracks(&self, tracks: &[HomeTrackId]) -> Result<()> {
        let snapshot = self.read()?;
        let local: HashSet<&HomeTrackId> = snapshot.tracks.iter().map(|t| &t.id).collect();
        match tracks.iter().find(|t| !local.contains(t)) {
            Some(missing) => bail!("No local track '{}' in the Traktor collection", missing.0),
            None => Ok(()),
        }
    }
}

impl HomeLibrary for TraktorHome {
    fn read(&self) -> Result<HomeSnapshot> {
        let src = self.read_file()?;
        let mut snapshot = HomeSnapshot::default();
        if let Some((_, collection)) = nml::find_element(&src, "COLLECTION")? {
            collection::read_tracks(&collection, &mut snapshot);
        }
        let playlists = Splice::parse(&src, "PLAYLISTS")?.element;
        let ids: HashSet<&HomeTrackId> = snapshot.tracks.iter().map(|t| &t.id).collect();
        snapshot.playlists = playlist_tree::read_nodes(&playlists, &ids)?;
        Ok(snapshot)
    }

    fn write_readiness(&self) -> WriteReadiness {
        collection_file::write_readiness(&self.collection_nml)
    }

    fn back_up(&self) -> Result<Option<PathBuf>> {
        collection_file::back_up(&self.collection_nml, &self.backup_dir).map(Some)
    }

    fn add_to_playlist(&mut self, playlist: &HomePlaylistId, track: &HomeTrackId) -> Result<()> {
        self.add_all_to_playlist(playlist, std::slice::from_ref(track))
            .map_err(|partly| partly.reason)
    }

    /// One write for all of them: they are all added or none are.
    fn add_all_to_playlist(
        &mut self,
        playlist: &HomePlaylistId,
        tracks: &[HomeTrackId],
    ) -> Result<(), PartlyWritten> {
        self.ensure_local_tracks(tracks)
            .and_then(|()| self.edit(|tree| tree.add_entries(playlist, tracks)))
            .map_err(|reason| PartlyWritten {
                created: false,
                added: 0,
                wanted: tracks.len(),
                reason,
            })
    }

    fn create_playlist(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        self.create_playlist_of(parent, name, &[])
    }

    /// One write, so the playlist has all of its tracks or is not created.
    fn create_playlist_of(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
        tracks: &[HomeTrackId],
    ) -> Result<HomePlaylistId> {
        self.ensure_local_tracks(tracks)?;
        self.edit(|tree| {
            let playlist = tree.add_playlist(parent, name)?;
            tree.add_entries(&playlist, tracks)?;
            Ok(playlist)
        })
    }

    fn create_folder(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        self.edit(|tree| tree.add_folder(parent, name))
    }

    fn set_genre(&mut self, track: &HomeTrackId, genre: &str) -> Result<()> {
        self.edit_section("COLLECTION", |entries| {
            collection::set_genre(entries, track, genre)
        })
    }
}

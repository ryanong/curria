//! The home library: the one DJ app (or directory of playlist files) that
//! owns the user's audio files and playlists. Curria reads it through a
//! [`HomeLibrary`] adapter and writes back only playlist membership and,
//! where the home keeps its own, a track's genre, each once approved.

#[cfg(all(target_os = "macos", feature = "apple-music"))]
pub mod apple_music;
pub mod file_genre;
// Shared by the file-backed homes; unused in a build with none of them.
#[cfg_attr(
    not(any(feature = "playlist-files", feature = "rekordbox", feature = "traktor")),
    allow(dead_code)
)]
pub mod file_tags;
#[cfg_attr(
    not(any(feature = "playlist-files", feature = "rekordbox", feature = "traktor")),
    allow(dead_code)
)]
pub(crate) mod lexical_path;
pub mod location;
#[cfg(feature = "playlist-files")]
mod m3u;
#[cfg(feature = "playlist-files")]
pub mod playlist_files;
#[cfg(feature = "rekordbox")]
pub mod rekordbox;
pub mod repository;
#[cfg(feature = "traktor")]
pub mod traktor;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::catalog::track_metadata::TrackMetadata;

pub use location::HomeLocation;
pub use repository::{HomeRepository, ReadCounts, TrainingPlaylist};

/// A track's identity in its home: a Rekordbox content ID, or a playlist-file
/// home's normalized relative path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HomeTrackId(pub String);

/// A playlist's or folder's identity in its home.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct HomePlaylistId(pub String);

/// One local track the home holds.
#[derive(Debug, Clone)]
pub struct HomeTrack {
    pub id: HomeTrackId,
    pub metadata: TrackMetadata,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistKind {
    Folder,
    Playlist,
    /// Rule-based: readable and trainable, never a write target.
    Smart,
}

/// A playlist or folder in the home's tree.
#[derive(Debug, Clone)]
pub struct PlaylistNode {
    pub id: HomePlaylistId,
    pub parent: Option<HomePlaylistId>,
    pub name: String,
    pub kind: PlaylistKind,
    /// Members in playlist order; empty for folders.
    pub members: Vec<HomeTrackId>,
}

/// Why an entry the home describes was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// Listed by the home with no local file, e.g. a streaming track.
    CloudOnly,
    FileNotFound,
    /// The file is copy-protected (DRM), so its audio cannot be read.
    Protected,
    Unreadable(String),
}

/// An old iTunes Store purchase with copy protection, which no home can read.
pub fn is_protected_file(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("m4p"))
}

#[derive(Debug, Clone)]
pub struct SkippedEntry {
    /// What the home called it: a path, a playlist line, a content ID.
    pub entry: String,
    pub reason: SkipReason,
}

/// Everything one read of the home found.
#[derive(Debug, Clone, Default)]
pub struct HomeSnapshot {
    pub tracks: Vec<HomeTrack>,
    pub playlists: Vec<PlaylistNode>,
    pub skipped: Vec<SkippedEntry>,
}

/// Whether the home can be written to right now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteReadiness {
    Ready,
    /// Writable once the user acts, e.g. "Close Rekordbox".
    Blocked(String),
    /// This home kind cannot perform the write at all.
    Unsupported(String),
}

/// The narrow contract every home kind implements. Write methods refuse to
/// run unless the home reports [`WriteReadiness::Ready`].
pub trait HomeLibrary {
    fn read(&self) -> Result<HomeSnapshot>;

    fn write_readiness(&self) -> WriteReadiness;

    /// Copy the home's library file aside before a batch of writes, returning
    /// where it went. `None` when writes only touch the playlist they edit.
    fn back_up(&self) -> Result<Option<PathBuf>>;

    /// Append `track` to the end of `playlist`.
    fn add_to_playlist(&mut self, playlist: &HomePlaylistId, track: &HomeTrackId) -> Result<()>;

    fn create_playlist(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId>;

    /// Create a playlist that holds `tracks` in this order. When some of them
    /// cannot be added, fails with [`PartlyWritten`].
    fn create_playlist_of(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
        tracks: &[HomeTrackId],
    ) -> Result<HomePlaylistId> {
        let playlist = self.create_playlist(parent, name)?;
        self.add_all_to_playlist(&playlist, tracks)
            .map_err(PartlyWritten::also_created)?;
        Ok(playlist)
    }

    /// Append `tracks` to the end of `playlist`, in this order. When only some
    /// of them could be added, fails with [`PartlyWritten`].
    fn add_all_to_playlist(
        &mut self,
        playlist: &HomePlaylistId,
        tracks: &[HomeTrackId],
    ) -> Result<(), PartlyWritten> {
        for (added, track) in tracks.iter().enumerate() {
            self.add_to_playlist(playlist, track)
                .map_err(|reason| PartlyWritten {
                    created: false,
                    added,
                    wanted: tracks.len(),
                    reason,
                })?;
        }
        Ok(())
    }

    fn create_folder(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId>;

    /// Set the genre the home keeps for `track`. Only homes that keep a
    /// genre apart from the file's can.
    fn set_genre(&mut self, _track: &HomeTrackId, _genre: &str) -> Result<()> {
        anyhow::bail!("This music library keeps no genres of its own")
    }

    /// Give `track` a BPM, if it still has the one this `replaces`, or none
    /// when it replaces none. Only homes that can take one, see
    /// [`HomeLocation::takes_bpm`].
    fn set_bpm(&mut self, _track: &HomeTrackId, _bpm: u32, _replaces: Option<u32>) -> Result<()> {
        anyhow::bail!("curria cannot give songs a BPM in this music library")
    }
}

/// A write that failed before all of a playlist's songs were in it.
#[derive(Debug, thiserror::Error)]
#[error("It was started but not finished, with {added} of {wanted} songs added: {reason:#}")]
pub struct PartlyWritten {
    /// The playlist itself was created.
    pub created: bool,
    pub added: usize,
    pub wanted: usize,
    pub reason: anyhow::Error,
}

impl PartlyWritten {
    /// The playlist is in the home, but something about it went wrong.
    #[cfg(feature = "rekordbox")]
    fn only_created(reason: anyhow::Error) -> Self {
        Self {
            created: true,
            added: 0,
            wanted: 0,
            reason,
        }
    }

    fn also_created(self) -> Self {
        Self {
            created: true,
            ..self
        }
    }

    /// Whether the home is different from before the write.
    pub fn changed_the_home(&self) -> bool {
        self.created || self.added > 0
    }
}

/// Fail unless `home` is ready to write.
pub(crate) fn ensure_writable(home: &dyn HomeLibrary) -> Result<()> {
    match home.write_readiness() {
        WriteReadiness::Ready => Ok(()),
        WriteReadiness::Blocked(reason) => {
            anyhow::bail!("Cannot write to the home library: {reason}")
        }
        WriteReadiness::Unsupported(reason) => {
            anyhow::bail!("Unsupported by this home library: {reason}")
        }
    }
}

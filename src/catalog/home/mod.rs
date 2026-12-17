//! The home library: the one DJ app (or directory of playlist files) that
//! owns the user's audio files and playlists. Curria reads it through a
//! [`HomeLibrary`] adapter and writes back only playlist membership.

pub mod file_tags;
pub(crate) mod lexical_path;
pub mod location;
mod m3u;
pub mod playlist_files;
#[cfg(feature = "rekordbox")]
pub mod rekordbox;
pub mod repository;

use anyhow::Result;
use std::path::PathBuf;

use crate::catalog::track_metadata::TrackMetadata;

pub use location::HomeLocation;
pub use repository::{HomeRepository, TrainingPlaylist};

/// A track's identity in its home: a Rekordbox content ID, or a playlist-file
/// home's normalized relative path.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HomeTrackId(pub String);

/// A playlist's or folder's identity in its home.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
    Unreadable(String),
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

    fn create_folder(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId>;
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

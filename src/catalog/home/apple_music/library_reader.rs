//! The only place that touches the iTunesLibrary framework: it turns Music's
//! items and playlists into plain structs, so nothing else sees `unsafe`.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use objc2_foundation::{NSNumber, NSString};
use objc2_itunes_library::{
    ITLibDistinguishedPlaylistKind, ITLibMediaItem, ITLibMediaItemMediaKind, ITLibPlaylist,
    ITLibPlaylistKind, ITLibrary,
};

/// The framework version whose fields curria reads.
const API_VERSION: &str = "1.1";

/// One media item, as Music lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MusicItem {
    pub id: String,
    pub is_song: bool,
    /// `None` when the item is in iCloud but not downloaded.
    pub path: Option<PathBuf>,
    pub is_protected: bool,
    pub title: String,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub genre: String,
    pub year: Option<i32>,
    pub track_number: Option<i32>,
    /// Music's 0–100 scale.
    pub rating: i32,
    pub duration_ms: u64,
    pub bpm: Option<f64>,
    pub play_count: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MusicPlaylistKind {
    Regular,
    Smart,
    Folder,
    /// Genius and Genius Mix playlists.
    Genius,
}

/// One playlist or folder, as Music lists it.
#[derive(Debug, Clone, PartialEq)]
pub struct MusicPlaylist {
    pub id: String,
    pub parent: Option<String>,
    pub name: String,
    pub kind: MusicPlaylistKind,
    /// Made by Music itself: Library, Music, Purchased and the like.
    pub is_built_in: bool,
    pub members: Vec<String>,
}

/// Everything one load of the library holds.
#[derive(Debug, Clone, Default)]
pub struct MusicLibrary {
    pub items: Vec<MusicItem>,
    pub playlists: Vec<MusicPlaylist>,
}

/// Load the library afresh, so writes made since the last load show.
pub fn load() -> Result<MusicLibrary> {
    let version = NSString::from_str(API_VERSION);
    let library = unsafe { ITLibrary::libraryWithAPIVersion_error(&version) }
        .map_err(|error| anyhow!("Could not read the Music library: {error}"))?;
    let items = unsafe { library.allMediaItems() };
    let playlists = unsafe { library.allPlaylists() };
    Ok(MusicLibrary {
        items: items.iter().map(|item| music_item(&item)).collect(),
        playlists: playlists
            .iter()
            .map(|playlist| music_playlist(&playlist))
            .collect(),
    })
}

/// Music's 16-hex-digit persistent ID, as its scripting interface writes it.
pub fn persistent_id(id: &NSNumber) -> String {
    format!("{:016X}", id.as_u64())
}

fn music_item(item: &ITLibMediaItem) -> MusicItem {
    unsafe {
        MusicItem {
            id: persistent_id(&item.persistentID()),
            is_song: item.mediaKind() == ITLibMediaItemMediaKind::KindSong,
            path: item
                .location()
                .and_then(|url| url.path())
                .map(|path| PathBuf::from(path.to_string())),
            is_protected: item.isDRMProtected(),
            title: item.title().to_string(),
            artist: item
                .artist()
                .and_then(|artist| artist.name())
                .map(|name| name.to_string()),
            album: item.album().title().map(|title| title.to_string()),
            genre: item.genre().to_string(),
            year: positive(item.year()),
            track_number: positive(item.trackNumber()),
            rating: item.rating() as i32,
            duration_ms: item.totalTime() as u64,
            bpm: positive(item.beatsPerMinute()).map(f64::from),
            play_count: item.playCount() as i32,
        }
    }
}

fn music_playlist(playlist: &ITLibPlaylist) -> MusicPlaylist {
    unsafe {
        MusicPlaylist {
            id: persistent_id(&playlist.persistentID()),
            parent: playlist.parentID().map(|id| persistent_id(&id)),
            name: playlist.name().to_string(),
            kind: match playlist.kind() {
                ITLibPlaylistKind::Folder => MusicPlaylistKind::Folder,
                ITLibPlaylistKind::Smart => MusicPlaylistKind::Smart,
                ITLibPlaylistKind::Regular => MusicPlaylistKind::Regular,
                _ => MusicPlaylistKind::Genius,
            },
            is_built_in: playlist.isPrimary()
                || playlist.distinguishedKind() != ITLibDistinguishedPlaylistKind::KindNone,
            members: playlist
                .items()
                .iter()
                .map(|item| persistent_id(&item.persistentID()))
                .collect(),
        }
    }
}

fn positive(value: usize) -> Option<i32> {
    i32::try_from(value).ok().filter(|value| *value > 0)
}

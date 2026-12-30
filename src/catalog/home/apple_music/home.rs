//! [`HomeLibrary`] for the Music library on this Mac.

use std::path::PathBuf;

use anyhow::{Result, anyhow};
use serde::Deserialize;

use crate::catalog::home::apple_music::jxa::{self, ScriptError};
use crate::catalog::home::apple_music::library_reader::{self, MusicPlaylist};
use crate::catalog::home::apple_music::membership_backup::BatchBackups;
use crate::catalog::home::apple_music::snapshot::to_snapshot;
use crate::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeSnapshot, HomeTrackId, PartlyWritten, WriteReadiness,
};

const PROBE: &str = r#"function run() { return Application("Music").name(); }"#;

/// argv: playlist ID, then track IDs. Never throws, so a partial add can say
/// how far it got.
const ADD: &str = r#"
function run(argv) {
  const music = Application("Music");
  const [playlistId, ...trackIds] = argv;
  let added = 0;
  try {
    const playlist = music.userPlaylists.whose({persistentID: playlistId})[0];
    const library = music.libraryPlaylists[0];
    for (const id of trackIds) {
      library.tracks.whose({persistentID: id})[0].duplicate({to: playlist});
      added += 1;
    }
    return JSON.stringify({added});
  } catch (error) {
    return JSON.stringify({added, error: String(error)});
  }
}"#;

/// argv: kind ("userPlaylist" or "folderPlaylist"), name, parent folder ID
/// or "". Prints the new playlist's persistent ID.
const CREATE: &str = r#"
function run(argv) {
  const music = Application("Music");
  const [kind, name, parentId] = argv;
  const made = parentId
    ? music.make({new: kind, at: music.playlists.whose({persistentID: parentId})[0], withProperties: {name}})
    : music.make({new: kind, withProperties: {name}});
  return made.persistentID();
}"#;

/// argv: track ID, genre.
const SET_GENRE: &str = r#"
function run(argv) {
  const music = Application("Music");
  const [trackId, genre] = argv;
  music.libraryPlaylists[0].tracks.whose({persistentID: trackId})[0].genre = genre;
}"#;

/// argv: track ID, BPM, the BPM it replaces, which is 0 for none.
/// Sets the BPM only while the track has the one replaced, and otherwise says
/// which it has.
const SET_BPM: &str = r#"
function run(argv) {
  const music = Application("Music");
  const [trackId, bpm, replaced] = argv;
  const track = music.libraryPlaylists[0].tracks.whose({persistentID: trackId})[0];
  const had = track.bpm();
  if (had !== Number(replaced)) return String(had);
  track.bpm = Number(bpm);
  return "";
}"#;

#[derive(Deserialize)]
struct AddOutcome {
    added: usize,
    error: Option<String>,
}

pub struct AppleMusicHome {
    backups: BatchBackups,
}

impl AppleMusicHome {
    pub fn new(backup_dir: PathBuf) -> Self {
        Self {
            backups: BatchBackups::new(backup_dir),
        }
    }

    fn back_up_before_change(&mut self, playlist: &HomePlaylistId) -> Result<()> {
        let current = current_playlist(playlist)?;
        self.backups.before_change(&current)
    }

    fn create(
        &self,
        kind: &str,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        let parent = parent.map_or("", |parent| parent.0.as_str());
        jxa::run(CREATE, &[kind, name, parent]).map(HomePlaylistId)
    }
}

impl HomeLibrary for AppleMusicHome {
    /// A fresh load every time, so writes since the last read show.
    fn read(&self) -> Result<HomeSnapshot> {
        Ok(to_snapshot(&library_reader::load()?))
    }

    fn write_readiness(&self) -> WriteReadiness {
        match jxa::run(PROBE, &[]) {
            Ok(_) => WriteReadiness::Ready,
            Err(error) => match error.downcast_ref::<ScriptError>() {
                Some(ScriptError::NotAuthorised) => {
                    WriteReadiness::Blocked(jxa::PERMISSION_NEEDED.into())
                }
                _ => WriteReadiness::Blocked(format!("{error:#}")),
            },
        }
    }

    /// Music's database is not copied; each existing playlist's membership
    /// is kept aside before its first change in this batch.
    fn back_up(&self) -> Result<Option<PathBuf>> {
        Ok(Some(self.backups.dir().to_path_buf()))
    }

    fn add_to_playlist(&mut self, playlist: &HomePlaylistId, track: &HomeTrackId) -> Result<()> {
        self.add_all_to_playlist(playlist, std::slice::from_ref(track))
            .map_err(|partly| partly.reason)
    }

    /// One script for the whole batch.
    fn add_all_to_playlist(
        &mut self,
        playlist: &HomePlaylistId,
        tracks: &[HomeTrackId],
    ) -> Result<(), PartlyWritten> {
        let failed = |added: usize, reason: anyhow::Error| PartlyWritten {
            created: false,
            added,
            wanted: tracks.len(),
            reason,
        };
        self.back_up_before_change(playlist)
            .map_err(|reason| failed(0, reason))?;
        let mut args = vec![playlist.0.as_str()];
        args.extend(tracks.iter().map(|track| track.0.as_str()));
        let printed = jxa::run(ADD, &args).map_err(|reason| failed(0, reason))?;
        let outcome: AddOutcome = serde_json::from_str(&printed)
            .map_err(|error| failed(0, anyhow!("Music answered oddly: {error}")))?;
        match outcome.error {
            Some(error) => Err(failed(outcome.added, anyhow!("Music refused: {error}"))),
            None => Ok(()),
        }
    }

    fn create_playlist(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        self.create("userPlaylist", parent, name)
    }

    fn create_folder(
        &mut self,
        parent: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        self.create("folderPlaylist", parent, name)
    }

    fn set_genre(&mut self, track: &HomeTrackId, genre: &str) -> Result<()> {
        jxa::run(SET_GENRE, &[&track.0, genre]).map(drop)
    }

    fn set_bpm(&mut self, track: &HomeTrackId, bpm: u32, replaces: Option<u32>) -> Result<()> {
        let replaced = replaces.unwrap_or(0).to_string();
        let had = jxa::run(SET_BPM, &[&track.0, &bpm.to_string(), &replaced])?;
        match had.trim() {
            "" => Ok(()),
            "0" => anyhow::bail!("It no longer has a BPM in Music"),
            had => anyhow::bail!("It already has {had} BPM in Music"),
        }
    }
}

/// The playlist as Music holds it now.
fn current_playlist(id: &HomePlaylistId) -> Result<MusicPlaylist> {
    library_reader::load()?
        .playlists
        .into_iter()
        .find(|playlist| playlist.id == id.0)
        .ok_or_else(|| anyhow!("No playlist {} in Music", id.0))
}

//! A playlist's membership kept aside before curria changes it, since
//! Music's library database cannot be copied safely.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::catalog::home::apple_music::library_reader::MusicPlaylist;

/// How many backups of one playlist to keep.
const KEPT_PER_PLAYLIST: usize = 10;

#[derive(Serialize)]
struct Membership<'a> {
    name: &'a str,
    persistent_ids: &'a [String],
}

/// Write `playlist`'s name and members, in order, to `dir`, keeping only the
/// newest backups of that playlist. The error names `dir`.
pub fn back_up(dir: &Path, playlist: &MusicPlaylist) -> Result<PathBuf> {
    write(dir, playlist).with_context(|| {
        format!(
            "Could not back up the playlist '{}' in {}",
            playlist.name,
            dir.display()
        )
    })
}

/// The playlists already backed up in the current write batch. Curria opens
/// the home afresh for each batch, so a batch lives as long as this does.
#[derive(Debug)]
pub struct BatchBackups {
    dir: PathBuf,
    backed_up: HashSet<String>,
}

impl BatchBackups {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            backed_up: HashSet::new(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Back up `playlist` unless this batch already has.
    pub fn before_change(&mut self, playlist: &MusicPlaylist) -> Result<()> {
        if self.backed_up.contains(&playlist.id) {
            return Ok(());
        }
        back_up(&self.dir, playlist)?;
        self.backed_up.insert(playlist.id.clone());
        Ok(())
    }
}

fn write(dir: &Path, playlist: &MusicPlaylist) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!("{}-{}.json", playlist.id, now_millis()));
    let membership = Membership {
        name: &playlist.name,
        persistent_ids: &playlist.members,
    };
    std::fs::write(&path, serde_json::to_vec_pretty(&membership)?)?;
    remove_old_backups(dir, &playlist.id)?;
    Ok(path)
}

fn remove_old_backups(dir: &Path, playlist_id: &str) -> Result<()> {
    let mut backups = backups_of(dir, playlist_id)?;
    backups.sort();
    let surplus = backups.len().saturating_sub(KEPT_PER_PLAYLIST);
    for (_, path) in backups.into_iter().take(surplus) {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

/// Each backup of the playlist with the time it was taken.
fn backups_of(dir: &Path, playlist_id: &str) -> Result<Vec<(u128, PathBuf)>> {
    let prefix = format!("{playlist_id}-");
    let mut backups = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let millis = path
            .file_stem()
            .and_then(|stem| stem.to_str()?.strip_prefix(&prefix)?.parse().ok());
        if let Some(millis) = millis {
            backups.push((millis, path));
        }
    }
    Ok(backups)
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::home::apple_music::library_reader::MusicPlaylistKind;

    fn backup_dir() -> PathBuf {
        std::env::temp_dir().join(format!("curria-music-backups-{}", uuid::Uuid::new_v4()))
    }

    fn sunday_waves() -> MusicPlaylist {
        MusicPlaylist {
            id: "00000000000000AA".into(),
            parent: None,
            name: "Sunday Waves".into(),
            kind: MusicPlaylistKind::Regular,
            is_built_in: false,
            members: vec!["0000000000000002".into(), "0000000000000001".into()],
        }
    }

    #[test]
    fn the_backup_lists_the_members_in_order() {
        let dir = backup_dir();

        let path = back_up(&dir, &sunday_waves()).unwrap();

        let saved: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(
            saved,
            serde_json::json!({
                "name": "Sunday Waves",
                "persistent_ids": ["0000000000000002", "0000000000000001"],
            })
        );
    }

    #[test]
    fn only_the_newest_ten_backups_of_a_playlist_are_kept() {
        let dir = backup_dir();
        std::fs::create_dir_all(&dir).unwrap();
        for millis in 1..=10 {
            std::fs::write(dir.join(format!("00000000000000AA-{millis}.json")), "{}").unwrap();
        }
        std::fs::write(dir.join("00000000000000BB-1.json"), "{}").unwrap();

        back_up(&dir, &sunday_waves()).unwrap();

        assert!(!dir.join("00000000000000AA-1.json").exists());
        assert_eq!(backups_of(&dir, "00000000000000AA").unwrap().len(), 10);
        assert!(dir.join("00000000000000BB-1.json").exists());
    }

    #[test]
    fn a_playlist_is_backed_up_once_per_batch() {
        let dir = backup_dir();
        let mut backups = BatchBackups::new(dir.clone());

        backups.before_change(&sunday_waves()).unwrap();
        backups.before_change(&sunday_waves()).unwrap();

        assert_eq!(backups_of(&dir, "00000000000000AA").unwrap().len(), 1);
    }

    #[test]
    fn a_failed_backup_names_where_it_was_going() {
        let blocker = backup_dir();
        std::fs::write(&blocker, "a file, not a folder").unwrap();

        let error = back_up(&blocker, &sunday_waves()).unwrap_err();

        assert!(error.to_string().contains(&blocker.display().to_string()));
    }
}

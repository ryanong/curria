//! Where a home library lives, as stored in the `home` table.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

use crate::catalog::home::HomeLibrary;
use crate::catalog::home::playlist_files::PlaylistFileHome;
use crate::infra::paths;

/// A home kind and the paths it needs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HomeLocation {
    /// A music directory plus a directory of `.m3u8` playlists.
    PlaylistFiles {
        music_dir: PathBuf,
        playlist_dir: PathBuf,
    },
    /// A Rekordbox 6/7 `master.db`; `backup_dir` receives a copy before
    /// every write batch.
    Rekordbox {
        master_db: PathBuf,
        backup_dir: PathBuf,
    },
}

impl HomeLocation {
    /// The Rekordbox library installed on this computer.
    pub fn installed_rekordbox() -> Result<Self> {
        Self::rekordbox_at(installed_master_db()?)
    }

    /// The Rekordbox library at `master_db`, backed up where curria keeps its
    /// own files.
    pub fn rekordbox_at(master_db: PathBuf) -> Result<Self> {
        Ok(Self::Rekordbox {
            master_db,
            backup_dir: paths::data_dir()?.join("backups").join("rekordbox"),
        })
    }

    /// The name stored in `home.kind`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::PlaylistFiles { .. } => "playlist_files",
            Self::Rekordbox { .. } => "rekordbox",
        }
    }

    /// Fail unless every path the home needs exists.
    pub fn check_exists(&self) -> Result<()> {
        let required: Vec<&PathBuf> = match self {
            Self::PlaylistFiles {
                music_dir,
                playlist_dir,
            } => vec![music_dir, playlist_dir],
            Self::Rekordbox { master_db, .. } => vec![master_db],
        };
        match required.into_iter().find(|path| !path.exists()) {
            Some(missing) => anyhow::bail!("{} does not exist", missing.display()),
            None => Ok(()),
        }
    }

    pub fn open(&self) -> Result<Box<dyn HomeLibrary>> {
        match self {
            Self::PlaylistFiles {
                music_dir,
                playlist_dir,
            } => Ok(Box::new(PlaylistFileHome::new(
                music_dir.clone(),
                playlist_dir.clone(),
            ))),
            Self::Rekordbox {
                master_db,
                backup_dir,
            } => open_rekordbox(master_db, backup_dir),
        }
    }
}

#[cfg(feature = "rekordbox")]
fn open_rekordbox(
    master_db: &std::path::Path,
    backup_dir: &std::path::Path,
) -> Result<Box<dyn HomeLibrary>> {
    use crate::catalog::home::rekordbox::RekordboxHome;
    Ok(Box::new(RekordboxHome::open(master_db, backup_dir)?))
}

#[cfg(not(feature = "rekordbox"))]
fn open_rekordbox(_: &std::path::Path, _: &std::path::Path) -> Result<Box<dyn HomeLibrary>> {
    anyhow::bail!(
        "This build of curria has no Rekordbox support; rebuild with the `rekordbox` feature"
    )
}

#[cfg(feature = "rekordbox")]
fn installed_master_db() -> Result<PathBuf> {
    Ok(rbox::core::locate_library()?.db_path)
}

#[cfg(not(feature = "rekordbox"))]
fn installed_master_db() -> Result<PathBuf> {
    anyhow::bail!("This build of curria has no Rekordbox support")
}

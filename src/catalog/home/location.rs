//! Where a home library lives, as stored in the `home` table.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::catalog::home::HomeLibrary;
use crate::catalog::home::playlist_files::PlaylistFileHome;
use crate::catalog::home::traktor::TraktorHome;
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
    /// A Traktor `collection.nml`; `backup_dir` receives a copy before every
    /// write batch.
    Traktor {
        collection_nml: PathBuf,
        backup_dir: PathBuf,
    },
}

/// Where Traktor keeps one folder per installed version, under the home
/// directory.
const NATIVE_INSTRUMENTS_DIR: &str = "Documents/Native Instruments";

const TRAKTOR_FOLDER_PREFIX: &str = "Traktor ";

const TRAKTOR_COLLECTION: &str = "collection.nml";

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

    /// The collection of the newest Traktor installed on this computer.
    /// Updating Traktor makes a new folder; choose the home again to follow.
    pub fn installed_traktor() -> Result<Self> {
        let home = std::env::var("HOME").context("HOME environment variable not set")?;
        Self::traktor_at(newest_traktor_collection(
            &Path::new(&home).join(NATIVE_INSTRUMENTS_DIR),
        )?)
    }

    /// The Traktor collection at `collection_nml`, backed up where curria
    /// keeps its own files.
    pub fn traktor_at(collection_nml: PathBuf) -> Result<Self> {
        Ok(Self::Traktor {
            collection_nml,
            backup_dir: paths::data_dir()?.join("backups").join("traktor"),
        })
    }

    /// The name stored in `home.kind`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::PlaylistFiles { .. } => "playlist_files",
            Self::Rekordbox { .. } => "rekordbox",
            Self::Traktor { .. } => "traktor",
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
            Self::Traktor { collection_nml, .. } => vec![collection_nml],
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
            Self::Traktor {
                collection_nml,
                backup_dir,
            } => Ok(Box::new(TraktorHome::new(collection_nml, backup_dir))),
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

/// The `collection.nml` in the highest-versioned `Traktor X.Y.Z` folder of
/// `native_instruments` that holds one.
fn newest_traktor_collection(native_instruments: &Path) -> Result<PathBuf> {
    let entries = std::fs::read_dir(native_instruments).into_iter().flatten();
    entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let version = traktor_version(&name)?;
            let collection = entry.path().join(TRAKTOR_COLLECTION);
            collection.is_file().then_some((version, collection))
        })
        .max_by(|(a, _), (b, _)| a.cmp(b))
        .map(|(_, collection)| collection)
        .with_context(|| {
            format!(
                "No Traktor collection was found in {}",
                native_instruments.display()
            )
        })
}

/// `[3, 11, 1]` for `Traktor 3.11.1`.
fn traktor_version(folder: &str) -> Option<Vec<u32>> {
    folder
        .strip_prefix(TRAKTOR_FOLDER_PREFIX)?
        .split('.')
        .map(|part| part.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn native_instruments(name: &str, versions: &[&str]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "curria-ni-{name}-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        for version in versions {
            let folder = dir.join(format!("Traktor {version}"));
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join(TRAKTOR_COLLECTION), "<NML/>").unwrap();
        }
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_newest_traktor_version_is_chosen() {
        let dir = native_instruments("several", &["3.9.2", "3.11.1", "3.10.0"]);

        let collection = newest_traktor_collection(&dir).unwrap();

        assert_eq!(
            collection,
            dir.join("Traktor 3.11.1").join(TRAKTOR_COLLECTION)
        );
    }

    #[test]
    fn a_version_folder_without_a_collection_is_passed_over() {
        let dir = native_instruments("empty-newest", &["3.10.0"]);
        std::fs::create_dir_all(dir.join("Traktor 3.11.1")).unwrap();

        let collection = newest_traktor_collection(&dir).unwrap();

        assert_eq!(
            collection,
            dir.join("Traktor 3.10.0").join(TRAKTOR_COLLECTION)
        );
    }

    #[test]
    fn no_traktor_installed_is_an_error() {
        let dir = native_instruments("none", &[]);

        let error = newest_traktor_collection(&dir).unwrap_err();

        assert!(
            error
                .to_string()
                .contains("No Traktor collection was found")
        );
    }
}

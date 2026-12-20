//! Where a home library lives, as stored in the `home` table.

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::catalog::home::HomeLibrary;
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
#[cfg(feature = "traktor")]
const NATIVE_INSTRUMENTS_DIR: &str = "Documents/Native Instruments";

#[cfg(feature = "traktor")]
const TRAKTOR_FOLDER_PREFIX: &str = "Traktor ";

#[cfg(feature = "traktor")]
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
        Self::traktor_at(installed_traktor_collection()?)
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
            } => open_playlist_files(music_dir, playlist_dir),
            Self::Rekordbox {
                master_db,
                backup_dir,
            } => open_rekordbox(master_db, backup_dir),
            Self::Traktor {
                collection_nml,
                backup_dir,
            } => open_traktor(collection_nml, backup_dir),
        }
    }
}

/// Why a home kind left out of this build cannot be used. Unused when every
/// home kind is built.
#[allow(dead_code)]
fn not_built(app: &str, feature: &str) -> anyhow::Error {
    anyhow::anyhow!(
        "This build of curria has no {app} support; rebuild with the `{feature}` feature"
    )
}

#[cfg(feature = "playlist-files")]
fn open_playlist_files(music_dir: &Path, playlist_dir: &Path) -> Result<Box<dyn HomeLibrary>> {
    use crate::catalog::home::playlist_files::PlaylistFileHome;
    Ok(Box::new(PlaylistFileHome::new(
        music_dir.to_path_buf(),
        playlist_dir.to_path_buf(),
    )))
}

#[cfg(not(feature = "playlist-files"))]
fn open_playlist_files(_: &Path, _: &Path) -> Result<Box<dyn HomeLibrary>> {
    Err(not_built("playlist folder", "playlist-files"))
}

#[cfg(feature = "traktor")]
fn open_traktor(collection_nml: &Path, backup_dir: &Path) -> Result<Box<dyn HomeLibrary>> {
    use crate::catalog::home::traktor::TraktorHome;
    Ok(Box::new(TraktorHome::new(collection_nml, backup_dir)))
}

#[cfg(not(feature = "traktor"))]
fn open_traktor(_: &Path, _: &Path) -> Result<Box<dyn HomeLibrary>> {
    Err(not_built("Traktor", "traktor"))
}

#[cfg(feature = "traktor")]
fn installed_traktor_collection() -> Result<PathBuf> {
    use anyhow::Context;
    let home = std::env::var("HOME").context("HOME environment variable not set")?;
    newest_traktor_collection(&Path::new(&home).join(NATIVE_INSTRUMENTS_DIR))
}

#[cfg(not(feature = "traktor"))]
fn installed_traktor_collection() -> Result<PathBuf> {
    Err(not_built("Traktor", "traktor"))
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
    Err(not_built("Rekordbox", "rekordbox"))
}

#[cfg(feature = "rekordbox")]
fn installed_master_db() -> Result<PathBuf> {
    Ok(rbox::core::locate_library()?.db_path)
}

#[cfg(not(feature = "rekordbox"))]
fn installed_master_db() -> Result<PathBuf> {
    Err(not_built("Rekordbox", "rekordbox"))
}

#[cfg(feature = "traktor")]
/// The `collection.nml` in the highest-versioned `Traktor X.Y.Z` folder of
/// `native_instruments` that holds one.
fn newest_traktor_collection(native_instruments: &Path) -> Result<PathBuf> {
    use anyhow::Context;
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

#[cfg(feature = "traktor")]
/// `[3, 11, 1]` for `Traktor 3.11.1`.
fn traktor_version(folder: &str) -> Option<Vec<u32>> {
    folder
        .strip_prefix(TRAKTOR_FOLDER_PREFIX)?
        .split('.')
        .map(|part| part.parse().ok())
        .collect()
}

#[cfg(all(test, feature = "traktor"))]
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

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
    /// The live Music library on a Mac; `backup_dir` receives a copy of a
    /// playlist's membership before its first change in a write batch.
    AppleMusic { backup_dir: PathBuf },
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
    /// Whether curria can give a song a BPM in this home.
    pub fn takes_bpm(&self) -> bool {
        matches!(self, Self::AppleMusic { .. })
    }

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

    /// The Music library on this Mac, backed up where curria keeps its own
    /// files.
    pub fn apple_music() -> Result<Self> {
        Ok(Self::AppleMusic {
            backup_dir: paths::data_dir()?.join("backups").join("apple-music"),
        })
    }

    /// Whether this Mac has a Music library with a song in it.
    #[cfg(all(target_os = "macos", feature = "apple-music"))]
    pub fn apple_music_found() -> bool {
        use crate::catalog::home::apple_music::library_reader;
        library_reader::load().is_ok_and(|library| library.items.iter().any(|item| item.is_song))
    }

    #[cfg(not(all(target_os = "macos", feature = "apple-music")))]
    pub fn apple_music_found() -> bool {
        false
    }

    /// The name stored in `home.kind`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::PlaylistFiles { .. } => "playlist_files",
            Self::Rekordbox { .. } => "rekordbox",
            Self::Traktor { .. } => "traktor",
            Self::AppleMusic { .. } => "apple_music",
        }
    }

    /// Fail unless every path the home needs exists. An Apple Music home
    /// needs a Mac with a Music library.
    pub fn check_exists(&self) -> Result<()> {
        if let Self::AppleMusic { .. } = self {
            return check_apple_music_exists();
        }
        let required: Vec<&PathBuf> = match self {
            Self::PlaylistFiles {
                music_dir,
                playlist_dir,
            } => vec![music_dir, playlist_dir],
            Self::Rekordbox { master_db, .. } => vec![master_db],
            Self::Traktor { collection_nml, .. } => vec![collection_nml],
            Self::AppleMusic { .. } => unreachable!("checked above"),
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
            Self::AppleMusic { backup_dir } => open_apple_music(backup_dir),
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

#[cfg(not(target_os = "macos"))]
fn check_apple_music_exists() -> Result<()> {
    anyhow::bail!("Apple Music homes need macOS")
}

#[cfg(target_os = "macos")]
fn check_apple_music_exists() -> Result<()> {
    match HomeLocation::apple_music_found() {
        true => Ok(()),
        false => anyhow::bail!("No Music library with songs was found on this Mac"),
    }
}

#[cfg(not(target_os = "macos"))]
fn open_apple_music(_: &Path) -> Result<Box<dyn HomeLibrary>> {
    anyhow::bail!("Apple Music homes need macOS")
}

#[cfg(all(target_os = "macos", not(feature = "apple-music")))]
fn open_apple_music(_: &Path) -> Result<Box<dyn HomeLibrary>> {
    Err(not_built("Apple Music", "apple-music"))
}

#[cfg(all(target_os = "macos", feature = "apple-music"))]
fn open_apple_music(backup_dir: &Path) -> Result<Box<dyn HomeLibrary>> {
    use crate::catalog::home::apple_music::AppleMusicHome;
    Ok(Box::new(AppleMusicHome::new(backup_dir.to_path_buf())))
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

#[cfg(test)]
mod apple_music_tests {
    use super::*;

    #[test]
    fn an_apple_music_home_survives_being_stored() {
        let location = HomeLocation::AppleMusic {
            backup_dir: PathBuf::from("/backups/apple-music"),
        };

        let stored = serde_json::to_string(&location).unwrap();

        assert_eq!(
            serde_json::from_str::<HomeLocation>(&stored).unwrap(),
            location
        );
    }

    #[test]
    fn the_apple_music_backups_sit_with_the_other_backups() {
        let HomeLocation::AppleMusic { backup_dir } = HomeLocation::apple_music().unwrap() else {
            panic!("not an Apple Music home");
        };

        assert!(backup_dir.ends_with("backups/apple-music"));
    }

    #[cfg(not(all(target_os = "macos", feature = "apple-music")))]
    #[test]
    fn apple_music_is_not_found_off_a_mac_or_without_the_feature() {
        assert!(!HomeLocation::apple_music_found());
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn an_apple_music_home_is_refused_off_a_mac() {
        let location = HomeLocation::AppleMusic {
            backup_dir: PathBuf::from("/backups/apple-music"),
        };

        let error = location.open().err().unwrap();

        assert_eq!(error.to_string(), "Apple Music homes need macOS");
    }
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

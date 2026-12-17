use anyhow::{Result, bail};
use std::path::PathBuf;

use crate::catalog::home::HomeLocation;
use crate::infra::paths;
use crate::library::Library;

/// The playlist directory a playlist-file home uses unless told otherwise.
const DEFAULT_PLAYLIST_DIR: &str = "Playlists";

/// `rekordbox` is `Some(None)` for `--rekordbox` with no path: the installed
/// library.
pub fn set(
    library: &Library,
    rekordbox: Option<Option<PathBuf>>,
    music_dir: Option<PathBuf>,
    playlist_dir: Option<PathBuf>,
) -> Result<()> {
    let location = match (rekordbox, music_dir) {
        (Some(master_db), None) => HomeLocation::Rekordbox {
            master_db: master_db.map(Ok).unwrap_or_else(installed_rekordbox)?,
            backup_dir: paths::data_dir()?.join("backups").join("rekordbox"),
        },
        (None, Some(music_dir)) => HomeLocation::PlaylistFiles {
            playlist_dir: playlist_dir.unwrap_or_else(|| music_dir.join(DEFAULT_PLAYLIST_DIR)),
            music_dir,
        },
        _ => bail!("Choose one home: --rekordbox [MASTER_DB] or --playlists <MUSIC_DIR>"),
    };

    let report = library.choose_home().run(&location)?;
    println!("Home library: {}", describe(&location));
    if report.replaced {
        println!("This replaces the previous home; the next sync re-matches tracks by path.");
    }
    if !report.unlinked_labels.is_empty() {
        println!(
            "Training playlists unlinked (labels and fits kept): {}",
            report.unlinked_labels.join(", ")
        );
    }
    println!("Run 'curria sync' to read it.");
    Ok(())
}

pub fn show(library: &Library) -> Result<()> {
    let Some(location) = library.homes().home()? else {
        println!("No home library chosen. Use 'curria home set'.");
        return Ok(());
    };
    println!("Home library: {}", describe(&location));
    for training in library.homes().training_playlists()? {
        let orphaned = if training.orphaned {
            " (playlist gone from the home)"
        } else {
            ""
        };
        println!("  trains '{}'{orphaned}", training.label);
    }
    Ok(())
}

fn describe(location: &HomeLocation) -> String {
    match location {
        HomeLocation::PlaylistFiles {
            music_dir,
            playlist_dir,
        } => format!(
            "playlist files — music in {}, playlists in {}",
            music_dir.display(),
            playlist_dir.display()
        ),
        HomeLocation::Rekordbox { master_db, .. } => format!("Rekordbox — {}", master_db.display()),
    }
}

#[cfg(feature = "rekordbox")]
fn installed_rekordbox() -> Result<PathBuf> {
    Ok(rbox::core::locate_library()?.db_path)
}

#[cfg(not(feature = "rekordbox"))]
fn installed_rekordbox() -> Result<PathBuf> {
    bail!("This build of curria has no Rekordbox support")
}

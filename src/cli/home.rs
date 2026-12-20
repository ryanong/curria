use anyhow::{Result, bail};
use std::path::PathBuf;

use crate::catalog::home::HomeLocation;
use crate::library::Library;

/// The playlist directory a playlist-file home uses unless told otherwise.
const DEFAULT_PLAYLIST_DIR: &str = "Playlists";

/// The `home set` flags. `rekordbox` and `traktor` are `Some(None)` when
/// given with no path: the installed library.
pub struct Choice {
    pub rekordbox: Option<Option<PathBuf>>,
    pub traktor: Option<Option<PathBuf>>,
    pub music_dir: Option<PathBuf>,
    pub playlist_dir: Option<PathBuf>,
}

impl Choice {
    fn location(self) -> Result<HomeLocation> {
        match (self.rekordbox, self.traktor, self.music_dir) {
            (Some(Some(master_db)), None, None) => HomeLocation::rekordbox_at(master_db),
            (Some(None), None, None) => HomeLocation::installed_rekordbox(),
            (None, Some(Some(collection_nml)), None) => HomeLocation::traktor_at(collection_nml),
            (None, Some(None), None) => HomeLocation::installed_traktor(),
            (None, None, Some(music_dir)) => Ok(HomeLocation::PlaylistFiles {
                playlist_dir: self
                    .playlist_dir
                    .unwrap_or_else(|| music_dir.join(DEFAULT_PLAYLIST_DIR)),
                music_dir,
            }),
            _ => bail!(
                "Choose one home: --rekordbox [MASTER_DB], --traktor [COLLECTION_NML] or --playlists <MUSIC_DIR>"
            ),
        }
    }
}

pub fn set(library: &Library, choice: Choice) -> Result<()> {
    let location = choice.location()?;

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
        HomeLocation::Traktor { collection_nml, .. } => {
            format!("Traktor — {}", collection_nml.display())
        }
        HomeLocation::AppleMusic { .. } => "Apple Music".to_string(),
    }
}

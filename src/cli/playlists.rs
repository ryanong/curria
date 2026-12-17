use anyhow::Result;
use std::path::Path;

use crate::catalog::home::PlaylistKind;
use crate::catalog::mark_training_playlist::{ExistingExamples, MarkOutcome};
use crate::library::Library;

pub fn list(library: &Library, training_only: bool) -> Result<()> {
    for entry in library.list_home_playlists().run()? {
        if training_only && entry.training_label.is_none() {
            continue;
        }
        let kind = match entry.kind {
            PlaylistKind::Folder => "folder".to_string(),
            PlaylistKind::Playlist => format!("{} tracks", entry.members),
            PlaylistKind::Smart => format!("{} tracks, smart", entry.members),
        };
        let training = entry
            .training_label
            .map(|l| format!("  → trains '{l}'"))
            .unwrap_or_default();
        println!("{}  ({kind}){training}", entry.path);
    }
    Ok(())
}

pub fn train_on(
    library: &Library,
    playlist_path: &str,
    label: Option<&str>,
    existing: Option<ExistingExamples>,
) -> Result<()> {
    let playlist = library.list_home_playlists().find(playlist_path)?;
    match library
        .mark_training_playlist()
        .run(&playlist.id, label, existing)?
    {
        MarkOutcome::Linked { label } => {
            println!(
                "'{playlist_path}' now trains '{label}'. Run 'curria sync' to pick up its tracks."
            )
        }
        MarkOutcome::NeedsDecision { label, outside } => println!(
            "'{label}' already has {} positive examples outside '{playlist_path}'.\n\
             Re-run with --add-existing to add them to the playlist, or --withdraw-existing to drop them.",
            outside.len()
        ),
    }
    Ok(())
}

pub fn train_off(library: &Library, label: &str) -> Result<()> {
    let withdrawn = library.unmark_training_playlist().run(label)?;
    println!("'{label}' no longer follows a playlist; {withdrawn} examples withdrawn.");
    Ok(())
}

pub fn from_folders(library: &Library, dir: &Path) -> Result<()> {
    for written in library.playlists_from_folders().run(dir)? {
        println!("Wrote {} ({} tracks)", written.playlist.0, written.tracks);
    }
    println!("Mark them with 'curria train-on <playlist>'.");
    Ok(())
}

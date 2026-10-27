use anyhow::Result;

use crate::catalog::label_track::LabelOutcome;
use crate::library::Library;

pub fn run(library: &Library, track_path: &str, label: &str, fit: u8) -> Result<()> {
    match library.label_track().run(track_path, label, Some(fit))? {
        LabelOutcome::Assigned { fit, .. } => println!("Added '{label}' at fit {fit}."),
        LabelOutcome::Rated { fit, .. } => println!("Rated '{label}' at fit {fit}."),
    }
    Ok(())
}

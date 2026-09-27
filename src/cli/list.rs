use anyhow::Result;

use crate::catalog::LabelSource;
use crate::catalog::list_tracks::TrackOrder;
use crate::library::Library;

pub fn run(library: &Library, label_filter: Option<&str>, sort_by: Option<&str>) -> Result<()> {
    let tracks = library
        .list_tracks()
        .run(label_filter, TrackOrder::parse(sort_by))?;

    if tracks.is_empty() {
        println!("No tracks found in the database.");
        return Ok(());
    }

    println!(
        "{:<30} {:<25} {:>6} {:>5} {:<30}",
        "Title", "Artist", "BPM", "Key", "Labels"
    );
    println!("{:-<98}", "");

    for listed in &tracks {
        let tags = &listed.track.tags;
        let title: String = tags
            .title
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(28)
            .collect();
        let artist: String = tags
            .artist
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(23)
            .collect();
        let bpm = tags
            .bpm
            .map(|b| format!("{:.0}", b))
            .unwrap_or_else(|| "-".to_string());
        let key = tags.key.as_deref().unwrap_or("-");

        // Provisional predictions — those assigned for a label the model has
        // not proved itself ready for — are excluded from the default listing:
        // they must not be presented alongside a ready label's verdict as
        // though the two carried the same authority.
        let label_str: String = listed
            .labels
            .iter()
            .filter(|l| !l.is_provisional())
            .map(|l| match l.source {
                LabelSource::Predicted { confidence, .. } => {
                    format!("{}({:.0}%)", l.name, confidence * 100.0)
                }
                LabelSource::Manual => l.name.clone(),
            })
            .collect::<Vec<_>>()
            .join(", ");

        println!(
            "{:<30} {:<25} {:>6} {:>5} {:<30}",
            title, artist, bpm, key, label_str
        );
    }

    println!("\n{} tracks listed.", tracks.len());
    Ok(())
}

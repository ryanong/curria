use anyhow::Result;

use crate::catalog::Label;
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

        let label_str: String = listed
            .labels
            .iter()
            .filter(|l| !listed.is_provisional_suggestion(l))
            .map(|l| describe_label(l, listed.scores.get(&l.name).map(|s| s.score)))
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

/// `name:5` for a reviewed fit, `name:4?` for a fit nobody has reviewed, and
/// `name(71%)` for an unrated suggestion with its latest score.
fn describe_label(label: &Label, score: Option<f64>) -> String {
    match (label.fit, score) {
        (Some(fit), _) if label.reviewed => format!("{}:{fit}", label.name),
        (Some(fit), _) => format!("{}:{fit}?", label.name),
        (None, Some(score)) => format!("{}({:.0}%)", label.name, score * 100.0),
        (None, None) => label.name.clone(),
    }
}

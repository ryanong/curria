use anyhow::Result;

use crate::store::Store;

/// Run the list command.
pub fn run(
    store: &Store,
    label_filter: Option<&str>,
    sort_by: Option<&str>,
) -> Result<()> {
    let mut tracks = store.get_all_tracks(label_filter)?;

    if tracks.is_empty() {
        println!("No tracks found in the database.");
        return Ok(());
    }

    // Sort
    match sort_by {
        Some("title") => tracks.sort_by(|a, b| a.title.cmp(&b.title)),
        Some("artist") => tracks.sort_by(|a, b| a.artist.cmp(&b.artist)),
        Some("bpm") => tracks.sort_by(|a, b| {
            a.bpm
                .partial_cmp(&b.bpm)
                .unwrap_or(std::cmp::Ordering::Equal)
        }),
        _ => {} // default order (by id)
    }

    // Print table header
    println!(
        "{:<30} {:<25} {:>6} {:>5} {:<30}",
        "Title", "Artist", "BPM", "Key", "Labels"
    );
    println!("{:-<98}", "");

    for track in &tracks {
        let title: String = track
            .title
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(28)
            .collect();
        let artist: String = track
            .artist
            .as_deref()
            .unwrap_or("(unknown)")
            .chars()
            .take(23)
            .collect();
        let bpm = track
            .bpm
            .map(|b| format!("{:.0}", b))
            .unwrap_or_else(|| "-".to_string());
        let key = track.key.as_deref().unwrap_or("-");

        // Get labels. Provisional predictions — those assigned for a label the
        // model has not proved itself ready for — are excluded from the default
        // listing (task 6.3/8.3): they must not be presented alongside a ready
        // label's verdict as though the two carried the same authority.
        let labels = store
            .get_labels_for_track(track.id)
            .unwrap_or_default();
        let label_str: String = labels
            .iter()
            .filter(|l| !l.provisional)
            .map(|l| {
                if l.source == "predicted" {
                    format!("{}({:.0}%)", l.label, l.confidence * 100.0)
                } else {
                    l.label.clone()
                }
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

//! Songs whose genre in the home differs from their file's wait to be given
//! the file's genre. The home itself is never written here.

use anyhow::Result;
use rusqlite::Connection;
use std::collections::HashMap;

use crate::catalog::TrackId;
use crate::catalog::home::{HomeSnapshot, HomeTrack, HomeTrackId};
use crate::catalog::waiting_changes::{ChangeId, HomeChange, WaitingChanges};

/// Bring the waiting genre changes in step with `snapshot`: queue one per
/// song that differs, update one whose file genre moved on, and drop one
/// whose song now agrees. Returns how many genre changes wait.
pub fn queue_home_genre_changes(
    conn: &Connection,
    snapshot: &HomeSnapshot,
    catalog_ids: &HashMap<HomeTrackId, TrackId>,
) -> Result<usize> {
    let waiting = WaitingChanges::over(conn);
    let mut queued = waiting_genres(&waiting)?;
    let mut count = 0;
    for track in &snapshot.tracks {
        let song = catalog_ids[&track.id];
        let wanted = differing_genre(track);
        let existing = queued.remove(&song);
        match (wanted, existing) {
            (Some(genre), Some((_, queued_genre))) if genre == queued_genre => count += 1,
            (Some(genre), existing) => {
                if let Some((id, _)) = existing {
                    waiting.discard(id)?;
                }
                waiting.queue(&set_genre(song, track, genre))?;
                count += 1;
            }
            (None, Some((id, _))) => waiting.discard(id)?,
            (None, None) => {}
        }
    }
    for (id, _) in queued.into_values() {
        waiting.discard(id)?;
    }
    Ok(count)
}

/// The file's genre, when the home keeps its own and it is different.
fn differing_genre(track: &HomeTrack) -> Option<String> {
    let home = track.metadata.home_genre.as_deref()?;
    let file = track.metadata.genre.as_deref().unwrap_or_default();
    (file != home).then(|| file.to_string())
}

fn set_genre(song: TrackId, track: &HomeTrack, genre: String) -> HomeChange {
    let title = track.metadata.title.clone();
    HomeChange::SetGenre {
        song,
        title: title.unwrap_or_else(|| track.metadata.path.clone()),
        genre,
    }
}

fn waiting_genres(waiting: &WaitingChanges) -> Result<HashMap<TrackId, (ChangeId, String)>> {
    Ok(waiting
        .list()?
        .into_iter()
        .filter_map(|change| match change.change {
            HomeChange::SetGenre { song, genre, .. } => Some((song, (change.id, genre))),
            _ => None,
        })
        .collect())
}

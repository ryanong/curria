//! A song on the clipboard: its artist and title for other apps, and which
//! song it is for this one. Text copied since takes its place.

use curria::catalog::TrackId;
use gpui_kit::{App, ClipboardItem, Entity};

use crate::state::LibraryState;

const SONG: &str = "curria-song:";

pub fn copy(song: TrackId, state: &Entity<LibraryState>, cx: &mut App) {
    let words = state.read(cx).artist_and_title(song);
    let which = format!("{SONG}{}", song.0);
    cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(words, which));
}

/// The song copied last, if nothing else was copied since.
pub fn copied(cx: &App) -> Option<TrackId> {
    let item = cx.read_from_clipboard()?;
    let song = item.metadata()?.strip_prefix(SONG)?.parse().ok()?;
    Some(TrackId(song))
}

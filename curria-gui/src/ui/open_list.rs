use gpui_kit::{App, Entity};

use curria::catalog::TrackId;

use crate::state::{Area, LibraryState, SongOrder};
use crate::ui::library_screen::LibraryScreen;
use crate::ui::tag_songs::TagSongs;

/// The song list of the open area, in the order it is shown. The tables know
/// how they are sorted; the state does not.
#[derive(Clone)]
pub struct OpenList {
    pub state: Entity<LibraryState>,
    pub library: Entity<LibraryScreen>,
    pub tag_songs: Entity<TagSongs>,
}

impl OpenList {
    /// The open list that has `song`.
    pub fn with(&self, song: TrackId, cx: &App) -> SongOrder {
        let state = self.state.read(cx);
        match state.navigation().current() {
            Area::Set(_) => state.list_beside_set_with(song),
            Area::NewSongs => state.new_songs().order(),
            Area::PersonalTag(_) | Area::SoundTag(_) => self.tag_songs.read(cx).order(cx),
            _ => self.library.read(cx).order_with(song, cx),
        }
    }
}

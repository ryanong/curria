//! Going from a song to everything by its artist or from its album, and back
//! to the whole library.

use curria::catalog::{Track, TrackId};

use super::{Area, ArtistSummary, LibraryState, Narrowing, SongFilter};

impl LibraryState {
    /// The song's artist, if it says one, to narrow the Library to.
    pub fn artist_of(&self, song: TrackId) -> Option<Narrowing> {
        Narrowing::to_artist_of(self.track(song)?)
    }

    /// The song's album, if it says one, to narrow the Library to.
    pub fn album_of(&self, song: TrackId) -> Option<Narrowing> {
        Narrowing::to_album_of(self.track(song)?)
    }

    fn track(&self, song: TrackId) -> Option<&Track> {
        self.tracks.find(song).map(|listed| &listed.track)
    }

    /// Open the Library on every song `narrowing` holds, with `song` selected.
    pub fn go_to(&mut self, narrowing: Narrowing, song: TrackId) {
        self.search.clear();
        self.tracks.filter_songs(SongFilter::Every);
        self.tracks.filter_by_label(None);
        self.tracks.narrow_to(Some(narrowing));
        self.open_area(Area::Library);
        self.select_song(song);
    }

    /// List the whole Library again. The search and the selection stay.
    pub fn stop_narrowing(&mut self) {
        self.tracks.narrow_to(None);
        self.search_again();
        self.rebuild_shown();
    }

    /// What the line above the narrowed list says.
    pub fn artist_summary(&self) -> Option<ArtistSummary> {
        let songs = self.tracks.narrowed_songs()?;
        Some(ArtistSummary::of(&songs, self.set.entries()))
    }
}

//! The saved sound tags with their song counts, and the songs of the one that
//! is open.

use curria::catalog::TrackId;
use curria::{SoundSong, SoundTagCount};

use super::{Area, LibraryState};
use crate::workers::{QueryCommand, RequestId, SoundChange};

#[derive(Default)]
pub struct Sounds {
    counts_request: Option<RequestId>,
    counts: Vec<SoundTagCount>,
    open: Option<String>,
    songs_request: Option<RequestId>,
    songs: Vec<SoundSong>,
    near_misses_request: Option<RequestId>,
    near_misses: usize,
    removing: Option<RequestId>,
}

impl Sounds {
    pub fn awaiting_counts(&mut self, request: RequestId) {
        self.counts_request = Some(request);
    }

    pub fn receive_counts(&mut self, request: RequestId, counts: Vec<SoundTagCount>) {
        if self.counts_request == Some(request) {
            self.counts = counts;
        }
    }

    pub fn open(&mut self, request: RequestId, term: String) {
        if self.open.as_deref() != Some(term.as_str()) {
            self.songs.clear();
            self.near_misses = 0;
        }
        self.open = Some(term);
        self.songs_request = Some(request);
    }

    /// Returns whether these are the songs asked for last.
    pub fn receive_songs(&mut self, request: RequestId, songs: Vec<SoundSong>) -> bool {
        let is_latest = self.songs_request == Some(request);
        if is_latest {
            self.songs = songs;
            self.songs_request = None;
        }
        is_latest
    }

    pub fn awaiting_near_misses(&mut self, request: RequestId) {
        self.near_misses_request = Some(request);
    }

    pub fn receive_near_misses(&mut self, request: RequestId, songs: usize) {
        if self.near_misses_request == Some(request) {
            self.near_misses = songs;
        }
    }

    /// How many songs the open sound tag's Suggestions would list.
    pub fn near_misses(&self) -> usize {
        self.near_misses
    }

    /// The saved sound tags, oldest first.
    pub fn saved_terms(&self) -> Vec<String> {
        self.counts.iter().map(|tag| tag.term.clone()).collect()
    }

    /// The saved sound tags with how many songs have each.
    pub fn counts(&self) -> &[SoundTagCount] {
        &self.counts
    }

    pub fn opened(&self) -> Option<&str> {
        self.open.as_deref()
    }

    /// The songs that have the open sound tag, most alike first.
    pub fn songs(&self) -> Vec<&SoundSong> {
        self.songs.iter().filter(|song| song.has_sound).collect()
    }

    /// How the user switched the open sound tag for a song, if they did.
    pub fn switch_of(&self, song: TrackId) -> Option<bool> {
        self.songs
            .iter()
            .find(|found| found.track_id == song)
            .filter(|found| found.switched)
            .map(|found| found.has_sound)
    }

    pub fn is_loading_songs(&self) -> bool {
        self.songs_request.is_some()
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.counts_request == Some(request) || self.songs_request == Some(request)
    }

    pub fn fail(&mut self) {
        self.songs_request = None;
    }

    /// Returns whether `request` removed the open sound tag, which is then
    /// closed.
    fn removed(&mut self, request: RequestId) -> bool {
        let is_removed = self.removing == Some(request);
        if is_removed {
            self.removing = None;
            self.open = None;
            self.songs.clear();
        }
        is_removed
    }
}

impl LibraryState {
    pub fn sounds(&self) -> &Sounds {
        &self.sounds
    }

    /// Read every saved sound tag, with its song count.
    pub(super) fn count_sound_tags(&mut self) {
        let request = self.take_request_id();
        self.sounds.awaiting_counts(request);
        self.queries.send(QueryCommand::CountSoundTags { request });
    }

    /// A filter by a sound tag that is no longer saved would list nothing.
    pub(super) fn sound_tags_known(&mut self) {
        let saved = self.sounds.saved_terms();
        self.change_every_filter(|filters| filters.tags.keep_sounds(&saved));
    }

    /// Read a sound tag's songs, most alike first.
    pub(super) fn open_sound(&mut self, term: String) {
        let request = self.take_request_id();
        self.sounds.open(request, term.clone());
        self.queries
            .send(QueryCommand::SoundSongs { request, term });
    }

    pub fn remove_open_sound(&mut self) {
        let Area::SoundTag(term) = self.navigation.current().clone() else {
            return;
        };
        let request = self.take_request_id();
        self.sounds.removing = Some(request);
        self.queries.send(QueryCommand::ChangeSound {
            request,
            change: SoundChange::Remove { term },
        });
    }

    pub(super) fn sound_changed(&mut self, request: RequestId) {
        self.suggested_answer_saved(request);
        if self.sounds.removed(request) && matches!(self.navigation.current(), Area::SoundTag(_)) {
            self.open_area(Area::Sounds);
        }
        self.reread_after_sound_change();
        self.sound_line_kept(request);
    }

    pub(super) fn reread_after_sound_change(&mut self) {
        self.genre_writes.write_queued();
        self.refresh_selected_details();
        self.list_songs_again();
        self.reread_sounds();
    }

    /// Read again how many songs each sound tag has, the open one's songs, and
    /// the suggestions beside them.
    pub(super) fn reread_sounds(&mut self) {
        self.count_sound_tags();
        if let Some(term) = self.sounds.opened().map(str::to_string) {
            self.open_sound(term);
        }
        self.recount_near_misses();
        self.suggest_sounds_if_shown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(term: &str, songs: usize) -> SoundTagCount {
        SoundTagCount {
            term: term.into(),
            songs,
        }
    }

    fn song(id: i64, has_sound: bool) -> SoundSong {
        SoundSong {
            track_id: TrackId(id),
            likeness: 0.4,
            has_sound,
            alike_enough: true,
            switched: !has_sound,
        }
    }

    #[test]
    fn counts_from_an_older_request_are_dropped() {
        let mut sounds = Sounds::default();
        sounds.awaiting_counts(RequestId(1));
        sounds.awaiting_counts(RequestId(2));

        sounds.receive_counts(RequestId(1), vec![count("piano", 3)]);

        assert!(sounds.saved_terms().is_empty());
    }

    #[test]
    fn a_song_switched_off_is_not_listed_though_its_switch_is_known() {
        let mut sounds = Sounds::default();
        sounds.open(RequestId(1), "piano".into());

        sounds.receive_songs(RequestId(1), vec![song(1, true), song(2, false)]);

        assert_eq!(sounds.songs(), [&song(1, true)]);
        assert_eq!(sounds.switch_of(TrackId(2)), Some(false));
    }
}

//! Adding a song to a set or tag from wherever it is listed, and taking that
//! back. Dropping, the song's menu and pasting all come here.

use anyhow::Result;
use curria::catalog::TrackId;
use curria::sets::{Set, SetId};
use curria::{AddedSong, AddedTo, SongTarget};

use super::{LibraryState, Notice, describe};
use crate::workers::QueryCommand;

impl LibraryState {
    /// Add a song to a set, after its last one, or to a tag. The open screen
    /// and its selection stay as they are.
    pub fn add_song(&mut self, song: TrackId, target: SongTarget) {
        match target {
            SongTarget::Set(set) if self.set.is_open(set) => self.add_to_open_set(song, set),
            _ => self.add_in_library(song, target),
        }
    }

    /// Put a copied song in the open set, after its selected song, or on the
    /// open tag. Other screens take none.
    pub fn paste_song(&mut self, song: TrackId) {
        match self.navigation.current().song_target() {
            Some(SongTarget::Set(set)) if self.set.is_open(set) => {
                let added = self.set.add(song);
                self.select_in_set_only();
                self.added_to_open_set(song, set, added);
            }
            Some(target) => self.add_song(song, target),
            None => {}
        }
    }

    /// Put things back as they were before the song was added, unless it has
    /// changed there since.
    pub fn undo_add(&mut self, added: AddedSong) {
        match added.to {
            AddedTo::Set(ref as_left) if self.set.is_open(as_left.id) => {
                self.take_out_of_open_set(&added, as_left)
            }
            _ => {
                let request = self.take_request_id();
                self.queries.send(QueryCommand::UndoAdd { request, added });
            }
        }
    }

    // ── The open set ────────────────────────────────────────────────────

    /// The open set is edited here, as saving it replaces what is stored.
    fn add_to_open_set(&mut self, song: TrackId, set: SetId) {
        let added = self.set.add_at_end(song);
        self.added_to_open_set(song, set, added);
    }

    fn added_to_open_set(&mut self, song: TrackId, set: SetId, added: Result<Option<Set>>) {
        self.rebuild_shown();
        match added {
            Ok(Some(edited)) => {
                self.save_set(edited.clone());
                self.refresh_selected_details();
                self.tell_added(AddedSong {
                    song,
                    to: AddedTo::Set(edited),
                });
            }
            Ok(None) => self.tell_already_there(song, &SongTarget::Set(set)),
            Err(error) => self.warn(describe(&error)),
        }
    }

    fn take_out_of_open_set(&mut self, added: &AddedSong, as_left: &Set) {
        let taken_out = self.set.take_out_unless_moved(added.song, as_left);
        self.rebuild_shown();
        match taken_out {
            Ok(Some(edited)) => {
                self.save_set(edited);
                self.refresh_selected_details();
            }
            Ok(None) => self.tell_changed_since(added),
            Err(error) => self.warn(describe(&error)),
        }
    }

    // ── Everything else ─────────────────────────────────────────────────

    fn add_in_library(&mut self, song: TrackId, target: SongTarget) {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::AddSong {
            request,
            song,
            target,
        });
    }

    pub(super) fn song_added(
        &mut self,
        song: TrackId,
        target: &SongTarget,
        added: Option<AddedSong>,
    ) {
        let Some(added) = added else {
            return self.tell_already_there(song, target);
        };
        self.forget_rating_followed_by(&added);
        if let SongTarget::PersonalTag(_) = target {
            self.new_songs.rated_elsewhere(song);
        }
        self.refresh_after_adding_to(target);
        self.tell_added(added);
    }

    pub(super) fn add_undone(&mut self, added: &AddedSong, is_undone: bool) {
        if is_undone {
            self.refresh_after_adding_to(&added.target());
        } else {
            self.tell_changed_since(added);
        }
    }

    fn refresh_after_adding_to(&mut self, target: &SongTarget) {
        match target {
            SongTarget::Set(set) => self.set_changed_in_library(*set),
            SongTarget::PersonalTag(_) => self.rating_changed(),
            SongTarget::SoundTag(_) => self.sound_changed(),
        }
    }

    /// A set opened while the library was changing it was read too early.
    fn set_changed_in_library(&mut self, set: SetId) {
        if self.set.is_open(set) {
            self.open_set(set);
        }
        self.refresh_sets();
        self.refresh_selected_details();
    }

    /// The player's Undo takes back a tag's latest rating, which is now the
    /// one that added it here.
    fn forget_rating_followed_by(&mut self, added: &AddedSong) {
        let target = added.target();
        let is_followed = self.last_rating.as_ref().is_some_and(|rating| {
            rating.track == added.song && SongTarget::PersonalTag(rating.tag.clone()) == target
        });
        if is_followed {
            self.last_rating = None;
        }
    }

    // ── What the user is told ───────────────────────────────────────────

    fn tell_added(&mut self, added: AddedSong) {
        let message = format!(
            "Added {} to {}",
            self.song_title(added.song),
            self.target_name(&added.target())
        );
        self.notices.push(Notice::Added { message, added });
    }

    fn tell_already_there(&mut self, song: TrackId, target: &SongTarget) {
        self.inform(format!(
            "{} is already in {}",
            self.song_title(song),
            self.target_name(target)
        ));
    }

    fn tell_changed_since(&mut self, added: &AddedSong) {
        self.inform(format!(
            "{} has changed in {} since, so nothing was undone",
            self.song_title(added.song),
            self.target_name(&added.target())
        ));
    }

    /// "Artist – Title", as other apps get a copied song.
    pub fn artist_and_title(&self, song: TrackId) -> String {
        let artist = match self.tracks.find(song) {
            Some(listed) => listed.track.tags.artist.as_deref().unwrap_or_default(),
            None => self.set.artist_of(song).unwrap_or_default(),
        };
        let title = self.song_title(song);
        if artist.is_empty() {
            title
        } else {
            format!("{artist} – {title}")
        }
    }

    pub(super) fn song_title(&self, song: TrackId) -> String {
        match self.tracks.find(song) {
            Some(listed) => listed.track.display_title().to_string(),
            None => self.set.title_of(song).unwrap_or("The song").to_string(),
        }
    }

    fn target_name(&self, target: &SongTarget) -> String {
        match target {
            SongTarget::Set(set) => self.set.name_of(*set).unwrap_or("the set").to_string(),
            SongTarget::PersonalTag(name) | SongTarget::SoundTag(name) => name.clone(),
        }
    }
}

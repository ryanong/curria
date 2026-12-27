//! Moving between areas, the song selected in each, and what the song
//! details panel does to that song.

use std::path::PathBuf;
use std::sync::Arc;

use curria::ListedTrack;
use curria::SongDetails;
use curria::catalog::TrackId;
use curria::sets::SetEntry;

use super::search_reasons::Reason;
use super::{Answer, Area, LibraryState, NameRow, SongOrder};
use crate::workers::{QueryCommand, RequestId, SoundChange};

impl LibraryState {
    pub fn open_area(&mut self, area: Area) {
        self.navigation.open(area.clone());
        self.area_opened();
        match area {
            Area::Sources => {
                self.refresh_playlists();
                self.refresh_sources();
            }
            Area::Settings => self.read_settings(),
            Area::Sounds => self.filter_sounds(self.sounds.filter().to_string()),
            Area::SoundTag(term) => self.open_sound(term),
            Area::Set(set) if self.set.set().map(|open| open.id) != Some(set) => self.open_set(set),
            _ => {}
        }
        // Beside a set the songs are suggestions; elsewhere, the library.
        self.rebuild_shown();
        self.ask_for_selected_details();
    }

    // ── The sidebar ─────────────────────────────────────────────────────

    /// Keep the sidebar's collapsed or expanded choice in this file.
    pub fn remember_sidebar_in(&mut self, file: PathBuf) {
        self.navigation.set_collapsed(file.exists());
        self.sidebar_file = Some(file);
    }

    pub fn collapse_or_expand_sidebar(&mut self) {
        let collapsed = !self.navigation.is_collapsed();
        self.navigation.set_collapsed(collapsed);
        // Collapsed, there is no box to clear them from.
        self.clear_sidebar_find();
        if let Some(file) = &self.sidebar_file {
            let stored = if collapsed {
                std::fs::write(file, "")
            } else {
                std::fs::remove_file(file)
            };
            if let Err(error) = stored {
                self.notices.push(super::Notice::Error(format!(
                    "Could not keep the sidebar's choice: {error}"
                )));
            }
        }
    }

    pub fn set_entries(&self) -> &[SetEntry] {
        self.set.entries()
    }

    pub fn saved_sound_tags(&self) -> Vec<String> {
        self.sounds.saved_terms()
    }

    pub fn saved_sound_tag_counts(&self) -> Vec<(String, usize)> {
        self.sounds.saved_counts()
    }

    // ── Songs in an area ────────────────────────────────────────────────

    /// The songs a personal tag's open tab or a sound tag area lists, most
    /// alike first for a sound tag.
    pub fn songs_in_open_area(&self) -> Arc<Vec<ListedTrack>> {
        let songs: Vec<ListedTrack> = match self.navigation.current() {
            Area::PersonalTag(tag) => self.songs_in_open_tag(tag),
            Area::SoundTag(_) => self
                .sounds
                .songs()
                .into_iter()
                .filter(|song| song.has_sound)
                .filter_map(|song| self.tracks.find(song.track_id).cloned())
                .collect(),
            _ => return self.shown_tracks(),
        };
        Arc::new(songs)
    }

    /// The songs shown, in the order the state has them.
    pub fn shown_order(&self) -> SongOrder {
        self.shown.iter().map(|song| song.track.id()).collect()
    }

    /// The songs among the search's name matches, best first.
    pub fn name_order(&self) -> SongOrder {
        self.name_rows
            .iter()
            .filter_map(|row| match row {
                NameRow::Song(song) => Some(song.listed.track.id()),
                NameRow::Set(_) => None,
            })
            .collect()
    }

    /// Why the search shown in Library found `song` by its sound.
    pub fn why_found(&self, song: TrackId) -> Option<&Reason> {
        let sounds_are_shown =
            self.navigation.is_open(&Area::Library) && self.search.scope().shows_sounds();
        self.search.reason_for(song).filter(|_| sounds_are_shown)
    }

    /// The open set's songs, in its order.
    pub fn set_order(&self) -> SongOrder {
        self.set
            .set()
            .into_iter()
            .flat_map(|set| set.songs())
            .collect()
    }

    /// With a set open there are three lists: the set, and beside it the
    /// suggestions and a search's name matches. The first that has `song`.
    pub fn list_beside_set_with(&self, song: TrackId) -> SongOrder {
        if self.set.set().is_some_and(|set| set.contains(song)) {
            return self.set_order();
        }
        let suggestions = self.shown_order();
        if suggestions.contains(&song) {
            suggestions
        } else {
            self.name_order()
        }
    }

    // ── The selected song ───────────────────────────────────────────────

    pub fn select_song(&mut self, song: TrackId) {
        self.navigation.select(song);
        self.ask_for_selected_details();
    }

    /// The song the details panel shows: the open new song in New songs,
    /// otherwise the one the user selected in the open area.
    pub fn selected_id(&self) -> Option<TrackId> {
        if self.navigation.is_open(&Area::NewSongs) {
            return self.new_songs.open().map(|song| song.listed().track.id());
        }
        self.navigation.selected()
    }

    /// The selected song that Copy and the song menu act on. New songs has
    /// none, as its answers wait to be confirmed.
    pub fn song_in_hand(&self) -> Option<TrackId> {
        match self.navigation.current() {
            Area::Set(_) => self.navigation.selected().or(self.set.selected()),
            Area::NewSongs => None,
            area if area.lists_songs() => self.navigation.selected(),
            _ => None,
        }
    }

    pub fn selected_song(&self) -> Option<&ListedTrack> {
        self.tracks.find(self.selected_id()?)
    }

    pub fn selected_details(&self) -> Option<&SongDetails> {
        self.song_panel.details_of(self.selected_id()?)
    }

    /// Ask for the shown song's details when they are neither here nor on
    /// the way.
    pub fn ask_for_selected_details(&mut self) {
        let Some(song) = self.selected_id() else {
            return;
        };
        if !self.song_panel.needs(song) {
            return;
        }
        let request = self.take_request_id();
        self.song_panel.awaiting(request, song);
        self.queries.send(QueryCommand::SongDetails {
            request,
            track: song,
        });
    }

    pub(super) fn song_details_arrived(&mut self, request: RequestId, details: SongDetails) {
        self.song_panel.receive(request, details);
    }

    /// Ask again after the song's tags or sets changed.
    pub(super) fn refresh_selected_details(&mut self) {
        self.song_panel.forget();
        self.ask_for_selected_details();
    }

    /// Answer a personal tag for the selected song.
    pub fn answer_for_selected(&mut self, tag: String, answer: Answer) {
        let Some(song) = self.selected_song() else {
            return;
        };
        let id = song.track.id();
        if self.suggests(&tag, id) {
            return self.answer_suggested(id, answer);
        }
        let path = song.track.path().to_string();
        self.send_label(path, tag, Some(answer.fit()));
    }

    /// Switch a saved sound tag on or off for the selected song, for good.
    pub fn switch_sound_for_selected(&mut self, term: String, is_on: bool) {
        let Some(track) = self.selected_id() else {
            return;
        };
        let request = self.take_request_id();
        self.queries.send(QueryCommand::ChangeSound {
            request,
            change: SoundChange::Switch { term, track, is_on },
        });
    }

    /// Open a set the selected song is in, with the song selected there.
    pub fn open_set_of_selected(&mut self, set: curria::sets::SetId) {
        let song = self.selected_id();
        self.open_area(Area::Set(set));
        if let Some(song) = song {
            self.select_set_song(song);
            self.navigation.select(song);
        }
    }
}

/// A sound tag as New songs shows it on a pill.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundSwitch {
    pub term: String,
    pub likeness: String,
    pub is_on: bool,
}

impl LibraryState {
    /// The shown song's saved sound tags, most alike first, as pills.
    pub fn sound_switches(&self) -> Vec<SoundSwitch> {
        self.selected_details()
            .map(|details| {
                details
                    .sounds
                    .iter()
                    .map(|sound| SoundSwitch {
                        term: sound.term.clone(),
                        likeness: super::song_panel::percent(sound.likeness),
                        is_on: sound.has_sound,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

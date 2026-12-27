//! What the song menu's side menus list: the user's tags and sets, those used
//! latest first, and how the song stands with each.

use curria::catalog::TrackId;
use curria::sets::{SetEntry, SetId};
use curria::{SongTarget, UsedLatest, closest_names};

use super::{Answer, LibraryState, answer_for};
use crate::workers::{QueryCommand, RequestId};

/// How many are listed until something is typed.
const LATEST: usize = 10;

/// What a side menu adds a song to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddTo {
    PersonalTag,
    SoundTag,
    Set,
}

/// A tag or set the song can be added to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddChoice {
    pub target: SongTarget,
    pub name: String,
    /// The folders a set is in: "Gigs / 2026".
    pub folders: Option<String>,
    /// The song's answer for a personal tag; Yes when it is in the set or
    /// has the sound.
    pub standing: Option<Answer>,
}

/// What the library last said about adding a song.
#[derive(Default)]
pub struct AddingFacts {
    request: Option<RequestId>,
    /// None until the library first answers.
    latest: Option<UsedLatest>,
    /// The song the menu is for, and the saved sound tags it has.
    song: Option<TrackId>,
    sounds: Vec<String>,
}

impl LibraryState {
    /// Ask what a song can be added to, as its menu opens.
    pub fn ask_where_to_add(&mut self, song: TrackId) {
        let request = self.take_request_id();
        self.adding.request = Some(request);
        if self.adding.song != Some(song) {
            self.adding.song = Some(song);
            self.adding.sounds.clear();
        }
        self.queries
            .send(QueryCommand::WhereToAdd { request, song });
    }

    /// Whether the library has said what there is, so none means none.
    pub fn knows_where_to_add(&self) -> bool {
        self.adding.latest.is_some()
    }

    pub(super) fn where_to_add_arrived(
        &mut self,
        request: RequestId,
        latest: UsedLatest,
        sounds: Vec<String>,
    ) {
        if self.adding.request == Some(request) {
            self.adding.latest = Some(latest);
            self.adding.sounds = sounds;
        }
    }

    /// Those whose name matches, best first; with nothing typed, those used
    /// latest.
    pub fn add_choices(&self, song: TrackId, to: AddTo, typed: &str) -> Vec<AddChoice> {
        let all = self.all_add_choices(song, to);
        if typed.trim().is_empty() {
            return all.into_iter().take(LATEST).collect();
        }
        closest_names(typed, all.iter().map(|choice| choice.name.as_str()))
            .into_iter()
            .map(|index| all[index].clone())
            .collect()
    }

    /// Every one of a kind, latest first.
    fn all_add_choices(&self, song: TrackId, to: AddTo) -> Vec<AddChoice> {
        let Some(latest) = &self.adding.latest else {
            return Vec::new();
        };
        match to {
            AddTo::PersonalTag => latest
                .personal_tags
                .iter()
                .map(|tag| self.personal_tag_choice(song, tag))
                .collect(),
            AddTo::SoundTag => latest
                .sound_tags
                .iter()
                .map(|term| self.sound_tag_choice(term))
                .collect(),
            AddTo::Set => latest
                .sets
                .iter()
                .filter_map(|set| self.set_entry(*set))
                .map(|entry| self.set_choice(song, entry))
                .collect(),
        }
    }

    fn personal_tag_choice(&self, song: TrackId, tag: &str) -> AddChoice {
        AddChoice {
            target: SongTarget::PersonalTag(tag.into()),
            name: tag.into(),
            folders: None,
            standing: self
                .tracks
                .find(song)
                .and_then(|listed| answer_for(listed, tag)),
        }
    }

    fn sound_tag_choice(&self, term: &str) -> AddChoice {
        let has_sound = self.adding.sounds.iter().any(|sound| sound == term);
        AddChoice {
            target: SongTarget::SoundTag(term.into()),
            name: term.into(),
            folders: None,
            standing: has_sound.then_some(Answer::Yes),
        }
    }

    fn set_choice(&self, song: TrackId, entry: &SetEntry) -> AddChoice {
        AddChoice {
            target: SongTarget::Set(entry.id),
            name: entry.name.clone(),
            folders: entry.folder.map(|folder| self.folder_path(folder)),
            standing: entry.songs.contains(&song).then_some(Answer::Yes),
        }
    }

    fn set_entry(&self, set: SetId) -> Option<&SetEntry> {
        self.set_entries().iter().find(|entry| entry.id == set)
    }
}

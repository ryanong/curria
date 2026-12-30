//! The Sounds screen: curria's vocabulary of sounds, filtered by what the
//! user types, and the songs of the sound they open.

use curria::catalog::TrackId;
use curria::{SoundSong, TermSummary};

use super::{LibraryState, SongOrder};
use crate::workers::{QueryCommand, RequestId, SoundChange};

/// The group saved sound tags are listed under, above the vocabulary's own.
pub const SAVED_GROUP: &str = "Your sound tags";

/// Terms under one heading.
#[derive(Debug, Clone, PartialEq)]
pub struct TermGroup {
    pub name: String,
    pub terms: Vec<TermSummary>,
}

#[derive(Default)]
pub struct Sounds {
    filter: String,
    terms_request: Option<RequestId>,
    terms: Vec<TermSummary>,
    open: Option<String>,
    songs_request: Option<RequestId>,
    songs: Vec<SoundSong>,
    near_misses_request: Option<RequestId>,
    near_misses: usize,
}

impl Sounds {
    pub fn awaiting_terms(&mut self, request: RequestId) {
        self.terms_request = Some(request);
    }

    pub fn filter_by(&mut self, filter: String) {
        self.filter = filter;
    }

    pub fn receive_terms(&mut self, request: RequestId, terms: Vec<TermSummary>) {
        if self.terms_request == Some(request) {
            self.terms = terms;
        }
    }

    /// With nothing typed, saved sound tags first, then the vocabulary in its
    /// groups. While filtering, one list of the matching terms.
    pub fn groups(&self) -> Vec<TermGroup> {
        let filter = self.filter.trim().to_lowercase();
        if !filter.is_empty() {
            let matches = |t: &&TermSummary| t.term.text.to_lowercase().contains(&filter);
            return vec![TermGroup {
                name: "Sounds".into(),
                terms: self.terms.iter().filter(matches).cloned().collect(),
            }];
        }
        let saved: Vec<_> = self.terms.iter().filter(|t| t.saved).cloned().collect();
        let mut groups: Vec<TermGroup> = Vec::new();
        if !saved.is_empty() {
            groups.push(TermGroup {
                name: SAVED_GROUP.into(),
                terms: saved,
            });
        }
        for term in &self.terms {
            match groups.iter_mut().find(|g| g.name == term.term.group) {
                Some(group) => group.terms.push(term.clone()),
                None => groups.push(TermGroup {
                    name: term.term.group.clone(),
                    terms: vec![term.clone()],
                }),
            }
        }
        groups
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

    /// The saved sound tags, as the terms last listed them.
    pub fn saved_terms(&self) -> Vec<String> {
        self.terms
            .iter()
            .filter(|t| t.saved)
            .map(|t| t.term.text.clone())
            .collect()
    }

    /// The saved sound tags with how many songs have each.
    pub fn saved_counts(&self) -> Vec<(String, usize)> {
        self.terms
            .iter()
            .filter(|t| t.saved)
            .map(|t| (t.term.text.clone(), t.songs))
            .collect()
    }

    pub fn opened(&self) -> Option<&str> {
        self.open.as_deref()
    }

    /// The open term's summary, once the terms have arrived.
    pub fn opened_summary(&self) -> Option<&TermSummary> {
        let open = self.open.as_deref()?;
        self.terms.iter().find(|t| t.term.text == open)
    }

    pub fn opened_is_saved(&self) -> bool {
        self.opened_summary().is_some_and(|t| t.saved)
    }

    /// The open term's songs, most alike first. A saved sound tag also lists
    /// the songs alike enough to have it but switched off, so they can be
    /// switched on again.
    pub fn songs(&self) -> Vec<&SoundSong> {
        let saved = self.opened_is_saved();
        self.songs
            .iter()
            .filter(|song| song.has_sound || (saved && song.alike_enough))
            .collect()
    }

    pub fn songs_with_sound(&self) -> usize {
        self.songs.iter().filter(|song| song.has_sound).count()
    }

    pub fn likeness_of(&self, song: TrackId) -> Option<f32> {
        self.find(song).map(|found| found.likeness)
    }

    pub fn has_sound(&self, song: TrackId) -> bool {
        self.find(song).is_some_and(|found| found.has_sound)
    }

    /// How the user switched the open sound for a song, if they did.
    pub fn switch_of(&self, song: TrackId) -> Option<bool> {
        self.find(song)
            .filter(|found| found.switched)
            .map(|found| found.has_sound)
    }

    fn find(&self, song: TrackId) -> Option<&SoundSong> {
        self.songs.iter().find(|found| found.track_id == song)
    }

    pub fn order(&self) -> SongOrder {
        self.songs().iter().map(|song| song.track_id).collect()
    }

    pub fn is_loading_songs(&self) -> bool {
        self.songs_request.is_some()
    }

    /// Show the switch at once; the stored list follows.
    pub fn switched(&mut self, track: TrackId, is_on: bool) {
        if let Some(song) = self.songs.iter_mut().find(|s| s.track_id == track) {
            song.has_sound = is_on;
            song.switched = true;
        }
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.terms_request == Some(request) || self.songs_request == Some(request)
    }

    pub fn fail(&mut self) {
        self.songs_request = None;
    }
}

impl LibraryState {
    pub fn sounds(&self) -> &Sounds {
        &self.sounds
    }

    /// Show the vocabulary's terms containing `filter` on the Sounds screen.
    pub fn filter_sounds(&mut self, filter: String) {
        self.sounds.filter_by(filter);
    }

    /// Read every term of the vocabulary, with its song count.
    pub(super) fn read_sound_terms(&mut self) {
        let request = self.take_request_id();
        self.sounds.awaiting_terms(request);
        self.queries.send(QueryCommand::SoundTerms { request });
    }

    /// A filter by a sound tag that is no longer saved would list nothing.
    pub(super) fn sound_tags_known(&mut self) {
        let saved = self.sounds.saved_terms();
        self.change_every_filter(|filters| filters.tags.keep_sounds(&saved));
    }

    /// Show a term's songs, most alike first.
    pub fn open_sound(&mut self, term: String) {
        let request = self.take_request_id();
        self.sounds.open(request, term.clone());
        self.queries
            .send(QueryCommand::SoundSongs { request, term });
    }

    pub fn save_open_sound(&mut self) {
        self.change_open_sound(|term| SoundChange::Save { term });
    }

    pub fn remove_open_sound(&mut self) {
        self.change_open_sound(|term| SoundChange::Remove { term });
    }

    /// Switch the open sound tag on or off for one song, for good.
    pub fn switch_sound(&mut self, track: TrackId, is_on: bool) {
        self.sounds.switched(track, is_on);
        self.change_open_sound(|term| SoundChange::Switch { term, track, is_on });
    }

    fn change_open_sound(&mut self, change: impl FnOnce(String) -> SoundChange) {
        let Some(term) = self.sounds.opened().map(str::to_string) else {
            return;
        };
        let request = self.take_request_id();
        self.queries.send(QueryCommand::ChangeSound {
            request,
            change: change(term),
        });
    }

    pub(super) fn sound_changed(&mut self) {
        self.genre_writes.write_queued();
        self.refresh_selected_details();
        self.list_songs_again();
        self.reread_sounds();
    }

    /// List the terms and the open one's songs again.
    pub(super) fn reread_sounds(&mut self) {
        self.read_sound_terms();
        if let Some(term) = self.sounds.opened().map(str::to_string) {
            self.open_sound(term);
        }
        self.recount_near_misses();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::sound_tags::vocabulary::Term;

    fn summary(text: &str, group: &str, saved: bool) -> TermSummary {
        TermSummary {
            term: Term {
                text: text.into(),
                group: group.into(),
                threshold: 0.3,
            },
            songs: 10,
            saved,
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

    fn names(groups: &[TermGroup]) -> Vec<&str> {
        groups.iter().map(|g| g.name.as_str()).collect()
    }

    #[test]
    fn with_nothing_typed_saved_sound_tags_come_first_then_the_groups() {
        let mut sounds = Sounds::default();
        sounds.awaiting_terms(RequestId(1));
        sounds.receive_terms(
            RequestId(1),
            vec![
                summary("piano", "Instruments", false),
                summary("female vocal", "Vocals", true),
            ],
        );

        let groups = sounds.groups();

        assert_eq!(names(&groups), [SAVED_GROUP, "Instruments", "Vocals"]);
        assert_eq!(groups[0].terms[0].term.text, "female vocal");
    }

    #[test]
    fn while_typing_the_matching_terms_are_one_list() {
        let mut sounds = Sounds::default();
        sounds.awaiting_terms(RequestId(1));
        sounds.receive_terms(
            RequestId(1),
            vec![
                summary("tribal drums", "Instruments", true),
                summary("piano", "Instruments", true),
            ],
        );

        sounds.filter_by("Trib".into());

        let groups = sounds.groups();
        assert_eq!(names(&groups), ["Sounds"]);
        assert_eq!(groups[0].terms.len(), 1);
        assert_eq!(sounds.saved_terms(), ["tribal drums", "piano"]);
    }

    #[test]
    fn terms_from_an_older_request_are_dropped() {
        let mut sounds = Sounds::default();
        sounds.awaiting_terms(RequestId(1));
        sounds.awaiting_terms(RequestId(2));

        sounds.receive_terms(RequestId(1), vec![summary("piano", "Instruments", false)]);

        assert!(sounds.groups().is_empty());
    }

    #[test]
    fn a_saved_sound_tag_lists_its_switched_off_songs_too() {
        let mut sounds = Sounds::default();
        sounds.awaiting_terms(RequestId(1));
        sounds.receive_terms(RequestId(1), vec![summary("piano", "Instruments", true)]);
        sounds.open(RequestId(2), "piano".into());

        sounds.receive_songs(RequestId(2), vec![song(1, true), song(2, false)]);

        assert_eq!(sounds.songs().len(), 2);
    }

    #[test]
    fn a_near_miss_switched_off_is_not_listed() {
        let mut sounds = Sounds::default();
        sounds.awaiting_terms(RequestId(1));
        sounds.receive_terms(RequestId(1), vec![summary("piano", "Instruments", true)]);
        sounds.open(RequestId(2), "piano".into());
        let near_miss = SoundSong {
            alike_enough: false,
            ..song(2, false)
        };

        sounds.receive_songs(RequestId(2), vec![song(1, true), near_miss]);

        assert_eq!(sounds.order().to_vec(), [TrackId(1)]);
    }

    #[test]
    fn a_previewed_term_lists_only_the_songs_that_have_it() {
        let mut sounds = Sounds::default();
        sounds.awaiting_terms(RequestId(1));
        sounds.receive_terms(RequestId(1), vec![summary("piano", "Instruments", false)]);
        sounds.open(RequestId(2), "piano".into());

        sounds.receive_songs(RequestId(2), vec![song(1, true), song(2, false)]);

        assert_eq!(sounds.songs().len(), 1);
    }

    #[test]
    fn a_switch_shows_at_once() {
        let mut sounds = Sounds::default();
        sounds.open(RequestId(1), "piano".into());
        sounds.receive_songs(RequestId(1), vec![song(1, true)]);

        sounds.switched(TrackId(1), false);

        assert!(!sounds.songs.first().unwrap().has_sound);
    }
}

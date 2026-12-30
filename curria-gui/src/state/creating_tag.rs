//! The Tags screen: how well each tag is known, and creating and teaching one.

use std::collections::HashMap;

use curria::catalog::{Example, Fit, Label, TrackId};
use curria::{HomePlaylistEntry, ListedTrack, MarkOutcome, PlaylistKind};

use super::tag_draft::AfterSaving;
use super::tag_standing::SongCount;
use super::{Answer, AnswerKey, Area, LibraryState, SongOrder, TagDraft, TagStanding, TeachWay};
use crate::workers::{JobKind, JobReport, QueryCommand, RequestId, UpdateSignal};

impl LibraryState {
    /// Every tag, those with the most left to learn first.
    pub fn tag_standings(&self) -> Vec<TagStanding> {
        let songs = songs_by_tag(self.tracks.all());
        let teaching = songs_by_tag(self.tracks.with_hidden());
        let mut standings: Vec<_> = self
            .tag_colours
            .names()
            .iter()
            .map(|tag| {
                let songs = songs.get(tag.as_str()).copied().unwrap_or_default();
                let teaching = teaching.get(tag.as_str()).copied().unwrap_or_default();
                TagStanding::of(tag, songs, teaching, self.tag_readiness.evidence_for(tag))
            })
            .collect();
        standings.sort_by_key(|standing| standing.status);
        standings
    }

    /// Genres the user chose not to make tags, with their songs.
    pub fn ignored_genres(&self) -> Vec<super::IgnoredGenre> {
        super::ignored_genres::ignored_genres(&self.ignored_genres, self.tracks.all())
    }

    /// How many songs curria needs before it can check itself on a tag.
    pub fn examples_needed(&self) -> usize {
        self.tag_readiness.examples_needed()
    }

    /// The Yes answers `tag` needs to be ready, as far as curria knows.
    pub fn yes_needed_for(&self, tag: &str) -> usize {
        self.tag_readiness.yes_needed_for(tag)
    }

    pub fn refresh_readiness(&mut self) {
        let request = self.take_request_id();
        self.tag_readiness.awaiting(request);
        self.queries.send(QueryCommand::AssessReadiness { request });
    }

    // ── Creating and teaching ───────────────────────────────────────────

    pub fn tag_draft(&self) -> Option<&TagDraft> {
        self.tag_draft.as_ref()
    }

    /// Changes only when another draft starts, so its screen can follow it.
    pub fn tag_draft_id(&self) -> Option<u64> {
        self.tag_draft.as_ref().map(|_| self.tag_draft_id)
    }

    fn begin_draft(&mut self, draft: TagDraft) {
        self.tag_draft_id = self.take_id();
        self.tag_draft = Some(draft);
    }

    /// The songs shown as closest to the new tag's description.
    pub fn closest_songs_order(&self) -> SongOrder {
        self.tag_draft
            .as_ref()
            .map(|draft| draft.shown_songs().into())
            .unwrap_or_default()
    }

    /// Start on an empty tag, once any answers for the open one are saved.
    pub fn start_new_tag(&mut self) {
        self.put_draft_away(AfterSaving::StartAnother);
    }

    /// Teach a tag the library has by describing it.
    pub fn keep_teaching(&mut self, tag: String) {
        let answers: Vec<_> = self
            .tracks
            .with_hidden()
            .iter()
            .filter_map(|listed| {
                let label = listed.labels.iter().find(|label| label.name == tag)?;
                Some((listed.track.id(), answer_held_by(label)?))
            })
            .collect();
        self.begin_draft(TagDraft::of_existing(tag, answers));
    }

    pub fn typing_tag_name(&mut self) {
        self.change_draft(TagDraft::typing_name);
    }

    pub fn name_tag(&mut self, typed: &str) {
        let taken = self.taken_names();
        self.change_draft(|draft| draft.name(typed, &taken));
    }

    pub fn change_tag_name(&mut self) {
        self.change_draft(TagDraft::change_name);
    }

    pub fn teach_by(&mut self, way: TeachWay) {
        self.change_draft(|draft| draft.teach_by(way));
    }

    /// List the songs closest to the description, or none while it is blank.
    pub fn describe_tag(&mut self, description: &str) {
        let description = description.trim().to_string();
        let request = self.take_request_id();
        let Some(draft) = &mut self.tag_draft else {
            return;
        };
        if description.is_empty() {
            return draft.clear_songs();
        }
        draft.searching(request);
        self.queries.send(QueryCommand::FindClosest {
            request,
            description,
        });
    }

    pub fn show_more_closest_songs(&mut self) {
        self.change_draft(TagDraft::show_more_songs);
    }

    pub fn answer_for_tag(&mut self, song: TrackId, answer: Answer) {
        self.change_draft(|draft| draft.answer(song, answer));
    }

    /// Rename the personal tag open in the sidebar.
    pub fn rename_open_tag(&mut self, to: &str) {
        let Area::PersonalTag(from) = self.navigation.current().clone() else {
            return;
        };
        self.rename_tag(&from, to);
    }

    pub fn rename_tag(&mut self, from: &str, to: &str) {
        self.leave_tag_alone();
        let request = self.take_request_id();
        self.queries.send(QueryCommand::RenameTag {
            request,
            from: from.to_string(),
            to: to.to_string(),
        });
    }

    /// Delete the personal tag open in the sidebar. The UI asks first.
    pub fn delete_open_tag(&mut self) {
        let Area::PersonalTag(tag) = self.navigation.current().clone() else {
            return;
        };
        self.delete_tag(&tag);
    }

    /// Delete a personal tag from every song. The UI asks first.
    pub fn delete_tag(&mut self, tag: &str) {
        self.leave_tag_alone();
        let request = self.take_request_id();
        self.queries.send(QueryCommand::DeleteTag {
            request,
            tag: tag.to_string(),
        });
    }

    /// Offer an ignored genre for review again.
    pub fn unignore_genre(&mut self, token: &str) {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::UnignoreGenre {
            request,
            token: token.to_string(),
        });
    }

    pub(super) fn tag_renamed(&mut self, from: &str, to: String) {
        if self
            .navigation
            .is_open(&Area::PersonalTag(from.to_string()))
        {
            self.open_tag_renamed(to.clone());
        }
        self.change_every_filter(|filters| filters.tags.tag_renamed(from, &to));
        self.inform(format!("{from} is now {to}."));
        self.tag_names_changed();
    }

    pub(super) fn tag_deleted(&mut self, tag: &str, songs: usize) {
        if self.navigation.is_open(&Area::PersonalTag(tag.to_string())) {
            self.navigation.open(Area::Tags);
            self.area_opened();
        }
        self.change_every_filter(|filters| filters.tags.tag_deleted(tag));
        self.inform(format!("{tag} was taken off {}.", super::songs(songs)));
        self.tag_names_changed();
    }

    /// Songs' genres follow, and the model learns the tags as they are now.
    fn tag_names_changed(&mut self) {
        self.genre_writes.write_queued();
        self.updates.send(UpdateSignal::Rated);
        self.refresh_tracks();
        self.refresh_readiness();
    }

    pub fn select_for_tag(&mut self, song: TrackId) {
        self.change_draft(|draft| draft.select(song));
    }

    /// Keys 1, 2 and 3 answer the selected song and move to the next one.
    /// Returns whether the key did anything.
    pub fn press_key_for_tag(&mut self, key: &str) -> bool {
        let Some(AnswerKey::Answer(answer)) = AnswerKey::for_key(key) else {
            return false;
        };
        self.change_draft(|draft| draft.answer_selected(answer));
        true
    }

    pub fn teach_tag_more(&mut self) {
        self.change_draft(TagDraft::teach_more);
    }

    /// The home's playlists that can teach a new tag.
    pub fn playlists_to_teach_from(&self) -> Vec<HomePlaylistEntry> {
        self.playlists
            .entries()
            .iter()
            .filter(|entry| entry.kind != PlaylistKind::Folder && entry.training_label.is_none())
            .cloned()
            .collect()
    }

    pub fn choose_playlist_for_tag(&mut self, playlist: HomePlaylistEntry) {
        self.change_draft(|draft| draft.choose_playlist(playlist));
    }

    pub fn create_tag(&mut self) {
        let can_create = self.tag_draft.as_ref().is_some_and(TagDraft::can_create);
        if !can_create || !self.draft_name_is_free() {
            return;
        }
        let playlist = self.tag_draft.as_ref().and_then(TagDraft::playlist_to_link);
        match playlist.cloned() {
            Some(playlist) => self.link_draft_to(playlist),
            None => self.save_draft(AfterSaving::ShowCreated),
        }
    }

    /// Leave the tag for later, keeping any answers.
    pub fn leave_tag(&mut self) {
        self.put_draft_away(AfterSaving::Leave);
    }

    /// The draft stays, with its answers, until they are in the library.
    fn put_draft_away(&mut self, then: AfterSaving) {
        match &self.tag_draft {
            Some(draft) if draft.is_saving() => {}
            Some(draft) if draft.has_unsaved_answers() => {
                if self.draft_name_is_free() {
                    self.save_draft(then);
                }
            }
            _ => self.go_on(then),
        }
    }

    fn go_on(&mut self, then: AfterSaving) {
        match then {
            AfterSaving::ShowCreated => {}
            AfterSaving::Leave => self.tag_draft = None,
            AfterSaving::StartAnother => {
                self.begin_draft(TagDraft::new());
                self.refresh_playlists();
            }
        }
    }

    fn change_draft(&mut self, change: impl FnOnce(&mut TagDraft)) {
        if let Some(draft) = &mut self.tag_draft {
            change(draft);
        }
    }

    fn draft_name_is_free(&mut self) -> bool {
        let taken = self.taken_names();
        self.tag_draft
            .as_mut()
            .is_some_and(|draft| draft.check_name(&taken))
    }

    /// A tag linked to a playlist has its name before it has any songs.
    fn taken_names(&self) -> Vec<String> {
        let linked = self
            .playlists
            .entries()
            .iter()
            .filter_map(|entry| entry.training_label.clone());
        self.tag_colours
            .names()
            .iter()
            .cloned()
            .chain(linked)
            .collect()
    }

    /// The playlist is linked before any answers are saved: linking a tag that
    /// has songs needs a decision about those outside the playlist.
    fn link_draft_to(&mut self, playlist: HomePlaylistEntry) {
        let request = self.take_request_id();
        let Some(draft) = &mut self.tag_draft else {
            return;
        };
        draft.saving(request, AfterSaving::ShowCreated);
        self.queries.send(QueryCommand::MarkTrainingPlaylist {
            request,
            playlist: playlist.id,
            label: Some(draft.tag().to_string()),
            existing: None,
        });
    }

    fn save_draft(&mut self, then: AfterSaving) {
        let request = self.take_request_id();
        let Some(draft) = &mut self.tag_draft else {
            return;
        };
        draft.saving(request, then);
        let unsaved = draft.unsaved_answers();
        if unsaved.is_empty() {
            return self.draft_saved();
        }
        self.queries.send(QueryCommand::RateTracks {
            request,
            label: draft.tag().to_string(),
            withdrawn: unsaved.withdrawn,
            ratings: unsaved
                .ratings
                .into_iter()
                .map(|(song, answer)| (song, fit_of(answer)))
                .collect(),
        });
    }

    fn draft_saved(&mut self) {
        if let Some(then) = self.tag_draft.as_mut().and_then(TagDraft::saved) {
            self.go_on(then);
        }
    }

    // ── Events ──────────────────────────────────────────────────────────

    pub(super) fn draft_owns(&self, request: RequestId) -> bool {
        self.tag_draft
            .as_ref()
            .is_some_and(|draft| draft.owns(request))
    }

    pub(super) fn closest_songs_found(
        &mut self,
        request: RequestId,
        songs: Vec<TrackId>,
        searchable: bool,
    ) {
        self.change_draft(|draft| draft.receive_songs(request, songs, searchable));
    }

    pub(super) fn draft_answers_saved(&mut self, request: RequestId, tracks: Vec<TrackId>) {
        if self.draft_owns(request) {
            self.draft_saved();
        }
        for track in tracks {
            self.new_songs.rated_elsewhere(track);
        }
        self.rating_changed();
    }

    pub(super) fn draft_playlist_marked(&mut self, outcome: MarkOutcome) {
        match outcome {
            MarkOutcome::Linked { .. } => {
                self.change_draft(TagDraft::linked);
                self.sync_is_wanted = true;
                self.sync_if_wanted();
                self.refresh_playlists();
                self.save_draft(AfterSaving::ShowCreated);
            }
            // Only a tag that got songs of its own meanwhile needs a decision.
            MarkOutcome::NeedsDecision { .. } => self.change_draft(TagDraft::name_was_taken),
        }
    }

    /// Reading the home gives the tag its playlist's songs. A job that is
    /// already running finishes first.
    pub(super) fn sync_if_wanted(&mut self) {
        if self.sync_is_wanted && self.running_job.is_none() {
            self.sync_is_wanted = false;
            self.start_job(JobKind::Sync);
        }
    }

    pub(super) fn learn_from_changed_playlists(&self, report: &JobReport) {
        let JobReport::Synced(report) = report else {
            return;
        };
        if report.training.iter().any(|change| change.changed()) {
            self.updates.send(UpdateSignal::Rated);
        }
    }
}

fn songs_by_tag(tracks: &[ListedTrack]) -> HashMap<&str, SongCount> {
    let mut songs: HashMap<&str, SongCount> = HashMap::new();
    for label in tracks.iter().flat_map(|listed| &listed.labels) {
        let count = songs.entry(&label.name).or_default();
        count.clear += usize::from(label.is_positive());
        count.partly += usize::from(label.is_partly());
        count.no += usize::from(label.is_negative());
    }
    songs
}

fn answer_held_by(label: &Label) -> Option<Answer> {
    Some(match label.fit?.role() {
        Example::Positive => Answer::Yes,
        Example::Partly => Answer::Partly,
        Example::Negative => Answer::No,
    })
}

fn fit_of(answer: Answer) -> Fit {
    Fit::new(answer.fit()).expect("every answer is a fit")
}

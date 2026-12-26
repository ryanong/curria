//! What the window shows, kept current from worker events. Views read it
//! and ask it to send commands; they never touch a `Library`. Nothing here
//! depends on the toolkit.

mod answer_key;
mod answers;
mod approvals;
mod counts;
mod creating_tag;
mod ignored_genres;
mod import_review;
mod job_status;
mod learning;
mod media;
mod model_download;
mod names;
mod navigation;
mod new_songs;
mod next_songs;
pub use next_songs::{Ranking, RankingKey};
mod notices;
mod player;
mod playlists;
mod review_action;
mod reviewed_song;
mod reviewing;
mod search;
mod search_reasons;
mod selection;
mod set_panel;
mod set_view;
mod settings;
mod shortcuts;
mod sidebar;
mod song_panel;
mod sounds;
mod sources;
mod suggestion_list;
mod tag_colours;
mod tag_draft;
mod tag_outcome;
mod tag_readiness;
mod tag_songs;
mod tag_standing;
mod tag_tabs;
#[cfg(test)]
mod tag_tabs_tests;
mod teaching_playlists;
#[cfg(test)]
pub(crate) mod test_tracks;
mod track_list;
mod track_row;
mod update_steps;
mod upkeep;

use std::sync::Arc;

use curria::catalog::rewrite_genres::GenreWriteReport;
use curria::catalog::{AudioSource, TrackId};
use curria::{LabelOutcome, ListedTrack, MarkOutcome, TrackOrder};

pub use answer_key::AnswerKey;
pub use answers::{Answer, Undoable, tag_to_add};
pub use approvals::{Approvals, ChangeRow, describe_change};
pub use counts::{counted, songs, with_thousands};
pub use ignored_genres::IgnoredGenre;
pub use import_review::{ImportDecisions, ImportReview, ReviewItem, ReviewStep, UseAs};
pub use job_status::{RunningJob, can_stop, job_name, roughly, time_left_words};
pub use learning::Learning;
pub use model_download::{FileState, ModelDownload, ModelFileRow, size};
pub use navigation::{Area, Navigation};
pub use new_songs::{Confirmation, NewSongs};
pub use notices::{Notice, describe};
pub use player::{Loaded, Player, SongOrder, position_of_click};
pub use playlists::Playlists;
pub use review_action::{KeyPress, ReviewAction};
pub use reviewed_song::{ReviewedSong, Standing};
pub use names::{NameRow, NamedSong, fit_words, set_length_words};
pub use search::{Scope, Search};
pub use search_reasons::{LeftOut, without_unwanted};
pub use selection::SoundSwitch;
pub use set_panel::{Landing, SetPanel};
pub use set_view::{Moment, SectionView, SetSong, SetView, SongName, TagRun};
pub use settings::{Confirming, Redo, Settings, SettingsFacts};
pub use song_panel::{Likeness, SongPanel, percent, personal_suggestions, sound_suggestions};
pub use sounds::{SAVED_GROUP, Sounds, TermGroup};
pub use sources::{HomeFolders, Sources, tilde};
pub use tag_colours::TagColours;
pub use tag_draft::{TagDraft, TagStep, TeachWay};
pub use tag_songs::answer_for;
pub use tag_tabs::TagTab;
pub use tag_standing::{NextStep, SongCount, TagStanding, TagStatus};
pub use teaching_playlists::{NewTeacher, Teacher, TeacherChange};
pub use track_list::{SongFilter, TrackList};
pub use track_row::{RowTag, SHAPE_PARTS, Suggestion, TrackRow};
pub use update_steps::{StepRow, StepState};

pub use sidebar::{
    FoundNames, FoundSet, MoveTarget, ShelfRow, Shelved, SidebarChoice, SidebarView,
};

use tag_readiness::TagReadiness;
use tag_tabs::TagTabs;

use crate::playback::PlaybackEvent;
use crate::workers::{
    Event, GenreWriteWorker, JobCommand, JobId, JobKind, JobWorker, ModelDownloadWorker,
    PlaybackCommand, PlaybackWorker, QueryCommand, QueryWorker, RequestId, SoundChange,
    UpdateSignal, UpdateWorker,
};

pub struct LibraryState {
    queries: QueryWorker,
    jobs: JobWorker,
    updates: UpdateWorker,
    genre_writes: GenreWriteWorker,
    playback: PlaybackWorker,
    model_files: ModelDownloadWorker,
    next_id: u64,
    navigation: Navigation,
    sidebar: sidebar::SidebarState,
    tracks: TrackList,
    search: Search,
    shown: Arc<Vec<ListedTrack>>,
    /// Every song's and set's name, folded for name search.
    names: names::NameIndex,
    /// The name matches the list shows, within the filters.
    name_rows: Vec<NameRow>,
    tag_colours: TagColours,
    ignored_genres: Vec<String>,
    player: Player,
    last_rating: Option<Undoable>,
    tag_tabs: TagTabs,
    new_songs: NewSongs,
    tag_readiness: TagReadiness,
    tag_draft: Option<TagDraft>,
    playlists: Playlists,
    sources: Sources,
    sounds: Sounds,
    models: ModelDownload,
    import_review: Option<ImportReview>,
    /// How many sound tags there were when the import review opened.
    sound_tags_before_import: usize,
    import_request: Option<RequestId>,
    running_job: Option<RunningJob>,
    /// A playlist was chosen to teach a tag, and its songs are still to be read.
    sync_is_wanted: bool,
    learning: Learning,
    set: SetPanel,
    song_panel: SongPanel,
    /// Where the sidebar's collapsed choice is kept; none in tests.
    sidebar_file: Option<std::path::PathBuf>,
    settings: Settings,
    notices: Vec<Notice>,
}

impl LibraryState {
    pub fn new(
        queries: QueryWorker,
        jobs: JobWorker,
        updates: UpdateWorker,
        genre_writes: GenreWriteWorker,
        playback: PlaybackWorker,
        model_files: ModelDownloadWorker,
    ) -> Self {
        Self {
            queries,
            jobs,
            updates,
            genre_writes,
            playback,
            model_files,
            next_id: 0,
            navigation: Navigation::default(),
            sidebar: sidebar::SidebarState::default(),
            tracks: TrackList::default(),
            search: Search::default(),
            shown: Arc::default(),
            names: names::NameIndex::default(),
            name_rows: Vec::new(),
            tag_colours: TagColours::default(),
            ignored_genres: Vec::new(),
            player: Player::default(),
            last_rating: None,
            tag_tabs: TagTabs::default(),
            new_songs: NewSongs::default(),
            tag_readiness: TagReadiness::default(),
            tag_draft: None,
            playlists: Playlists::default(),
            sources: Sources::default(),
            sounds: Sounds::default(),
            models: ModelDownload::default(),
            import_review: None,
            sound_tags_before_import: 0,
            import_request: None,
            running_job: None,
            sync_is_wanted: false,
            learning: Learning::default(),
            set: SetPanel::default(),
            song_panel: SongPanel::default(),
            sidebar_file: None,
            settings: Settings::default(),
            notices: Vec::new(),
        }
    }

    // ── Reading ─────────────────────────────────────────────────────────

    pub fn tracks(&self) -> &TrackList {
        &self.tracks
    }

    pub fn search(&self) -> &Search {
        &self.search
    }

    /// The tracks the list shows: search hits while a search is active,
    /// otherwise the library, in both cases within the tag filter.
    pub fn shown_tracks(&self) -> Arc<Vec<ListedTrack>> {
        self.shown.clone()
    }

    /// The search's name matches, best first, within the filters.
    pub fn name_rows(&self) -> &[NameRow] {
        &self.name_rows
    }

    pub fn navigation(&self) -> &Navigation {
        &self.navigation
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    pub fn tag_colours(&self) -> &TagColours {
        &self.tag_colours
    }

    /// The row of the song that is loaded in the player.
    pub fn playing_row(&self) -> Option<TrackRow> {
        let loaded = self.player.loaded()?;
        self.tracks.find(loaded.track).map(TrackRow::of)
    }

    /// The rating the user can take back, if they have made one.
    pub fn last_rating(&self) -> Option<&Undoable> {
        self.last_rating.as_ref()
    }

    pub fn playlists(&self) -> &Playlists {
        &self.playlists
    }

    pub fn running_job(&self) -> Option<&RunningJob> {
        self.running_job.as_ref()
    }

    /// Show `job` as running without starting any work, for drawing the
    /// progress in screenshots.
    #[doc(hidden)]
    pub fn show_made_up_job(&mut self, job: RunningJob) {
        self.running_job = Some(job);
    }

    pub fn learning(&self) -> &Learning {
        &self.learning
    }

    /// Notices not yet shown; the window shows each once.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    // ── Browsing and search ─────────────────────────────────────────────

    /// Fetch the list again; an older list still in flight is dropped.
    pub fn refresh_tracks(&mut self) {
        let request = self.take_request_id();
        self.tracks.awaiting(request);
        self.queries.send(QueryCommand::ListTracks {
            request,
            label: None,
            order: TrackOrder::Id,
        });
        let request = self.take_request_id();
        self.queries.send(QueryCommand::ListTags { request });
        let request = self.take_request_id();
        self.new_songs.awaiting(request);
        self.queries.send(QueryCommand::ListUnrated { request });
    }

    pub fn filter_by_label(&mut self, label: Option<String>) {
        self.tracks.filter_by_label(label);
        self.rebuild_shown();
    }

    pub fn filter_songs(&mut self, filter: SongFilter) {
        self.tracks.filter_songs(filter);
        self.rebuild_shown();
    }

    /// Show names, sounds or both; nothing is searched again.
    pub fn choose_scope(&mut self, scope: Scope) {
        self.search.choose_scope(scope);
    }

    // ── Sounds ──────────────────────────────────────────────────────────

    pub fn sounds(&self) -> &Sounds {
        &self.sounds
    }

    /// List the vocabulary's terms containing `filter`, with song counts.
    pub fn filter_sounds(&mut self, filter: String) {
        let request = self.take_request_id();
        self.sounds.awaiting_terms(request, filter.clone());
        self.queries
            .send(QueryCommand::SoundTerms { request, filter });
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

    fn sound_changed(&mut self) {
        self.genre_writes.write_queued();
        self.refresh_selected_details();
        self.filter_sounds(self.sounds.filter().to_string());
        if let Some(term) = self.sounds.opened().map(str::to_string) {
            self.open_sound(term);
        }
    }

    /// Match names as the query is typed; sounds wait for Enter. An empty
    /// query clears the search.
    pub fn type_query(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            return self.clear_search();
        }
        if query == self.search.query() {
            return;
        }
        self.search.typed(query);
        self.match_names();
        self.rebuild_shown();
    }

    /// Search within the label filter; an empty query clears the search.
    pub fn search_for(&mut self, query: String) {
        let query = query.trim().to_string();
        if query.is_empty() {
            self.clear_search();
            return;
        }
        let request = self.take_request_id();
        let label = self.tracks.label_filter().map(str::to_string);
        self.search.awaiting(request, query.clone());
        self.match_names();
        self.rebuild_shown();
        self.queries.send(QueryCommand::Search {
            request,
            query,
            label,
        });
    }

    pub fn clear_search(&mut self) {
        self.search.clear();
        self.rebuild_shown();
    }

    // ── Playing ─────────────────────────────────────────────────────────

    /// Play a song from `fraction` of the way along it, from 0 to 1. Next and
    /// previous then follow `list`, where the user played it.
    pub fn play(&mut self, id: TrackId, fraction: f32, list: SongOrder) {
        let Some(source) = self
            .tracks
            .find(id)
            .map(|listed| listed.track.source.clone())
        else {
            return;
        };
        let from_secs = source
            .duration_secs
            .map_or(0.0, |duration| position_of_click(duration, fraction));
        self.play_from(source, from_secs, list);
    }

    /// Play the loaded song again from `fraction` of the way along it, still
    /// following the list it was played from.
    pub fn play_loaded(&mut self, fraction: f32) {
        if let Some(loaded) = self.player.loaded() {
            let (song, list) = (loaded.track, loaded.played_from.clone());
            self.play(song, fraction, list);
        }
    }

    /// Play the song the details panel shows. Only a song that is not loaded
    /// yet is played from `open_list`.
    pub fn play_in_details(&mut self, id: TrackId, fraction: f32, open_list: SongOrder) {
        if self.player.has_loaded(id) {
            self.play_loaded(fraction);
        } else {
            self.play(id, fraction, open_list);
        }
    }

    fn play_from(&mut self, source: AudioSource, from_secs: f64, list: SongOrder) {
        self.player
            .requested(source.id, source.path.clone(), source.duration_secs, list);
        self.playback.send(PlaybackCommand::Play {
            path: source.path,
            from_secs,
        });
    }

    /// The play button on a song's row: pause or resume the song that is
    /// loaded, or start it from its beginning, following the row's `list`.
    pub fn play_or_pause(&mut self, id: TrackId, list: SongOrder) {
        match self.player.loaded() {
            Some(loaded) if loaded.track == id && !loaded.ended => self.toggle_playback(),
            _ => self.play(id, 0.0, list),
        }
    }

    pub fn toggle_playback(&mut self) {
        let Some(loaded) = self.player.loaded() else {
            return;
        };
        match (loaded.playing, loaded.ended) {
            (true, _) => self.playback.send(PlaybackCommand::Pause),
            (false, true) => self.play_loaded(0.0),
            (false, false) => self.playback.send(PlaybackCommand::Resume),
        }
    }

    // ── Labelling ───────────────────────────────────────────────────────

    /// Answer the player's question about the song that is loaded.
    pub fn answer_suggestion(&mut self, answer: Answer) {
        let Some(row) = self.playing_row() else {
            return;
        };
        let Some(suggestion) = row.suggestion else {
            return;
        };
        self.rate_loaded(row.id, row.path, suggestion.tag, Some(answer.fit()));
    }

    /// Add a tag, existing or new, to the song that is loaded.
    pub fn add_tag_to_playing(&mut self, typed: &str) {
        let Some(row) = self.playing_row() else {
            return;
        };
        let song_tags: Vec<String> = row.tags.iter().map(|tag| tag.name.clone()).collect();
        let Some(tag) = tag_to_add(self.tag_colours.names(), &song_tags, typed) else {
            return;
        };
        self.rate_loaded(row.id, row.path, tag, None);
    }

    /// Take back the player's latest answer or added tag.
    pub fn undo_last_rating(&mut self) {
        let Some(Undoable { track, tag }) = self.last_rating.take() else {
            return;
        };
        let request = self.take_request_id();
        self.queries.send(QueryCommand::UndoRating {
            request,
            track,
            label: tag,
        });
    }

    fn rate_loaded(&mut self, track: TrackId, path: String, tag: String, fit: Option<u8>) {
        self.last_rating = Some(Undoable {
            track,
            tag: tag.clone(),
        });
        self.send_label(path, tag, fit);
    }

    pub(super) fn send_label(
        &mut self,
        path: String,
        label: String,
        fit: Option<u8>,
    ) -> RequestId {
        let request = self.take_request_id();
        self.queries.send(QueryCommand::Label {
            request,
            path,
            label,
            fit,
        });
        request
    }

    pub fn refresh_playlists(&mut self) {
        let request = self.take_request_id();
        self.playlists.awaiting(request);
        self.queries.send(QueryCommand::ListPlaylists { request });
    }

    /// Fetch everything the window shows, as when the app starts.
    pub fn load_library(&mut self) {
        self.refresh_tracks();
        self.refresh_playlists();
        self.refresh_readiness();
        self.open_latest_set();
        self.refresh_sources();
        self.filter_sounds(String::new());
    }

    // ── Jobs ────────────────────────────────────────────────────────────

    /// Start a job unless one is already running; jobs run one at a time.
    fn start_job(&mut self, kind: JobKind) {
        if self.running_job.is_some() {
            return;
        }
        let job = RunningJob::new(JobId(self.take_id()), kind.clone());
        self.jobs.send(JobCommand {
            job: job.id,
            kind,
            cancel: job.cancel.clone(),
        });
        self.running_job = Some(job);
    }

    pub fn cancel_job(&self) {
        if let Some(job) = &self.running_job {
            job.cancel.cancel();
        }
    }

    // ── Learning ────────────────────────────────────────────────────────

    /// The user is working, so a check that waited for them to leave stops.
    pub fn user_is_active(&self) {
        self.updates.send(UpdateSignal::Active);
    }

    // ── Events ──────────────────────────────────────────────────────────

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Tracks { request, tracks } => {
                if self.tracks.receive(request, tracks) {
                    self.suggestions_after_library_read();
                }
                self.names.fold_songs(self.tracks.all());
                self.match_names();
            }
            Event::SearchResults { request, report } => {
                self.search.receive(request, report, &self.tracks);
                self.match_names();
            }
            Event::ClosestSongs {
                request,
                songs,
                searchable,
            } => self.closest_songs_found(request, songs, searchable),
            Event::TracksRated { request, tracks } => self.draft_answers_saved(request, tracks),
            Event::Readiness {
                request,
                assessment,
                examples_needed,
            } => self
                .tag_readiness
                .receive(request, assessment, examples_needed),
            Event::Tags {
                tags,
                ignored_genres,
                ..
            } => {
                self.tag_colours.know(tags);
                self.ignored_genres = ignored_genres;
            }
            Event::Unrated { request, songs } => {
                let (reviewing, before) = (self.is_reviewing(), self.open_new_song());
                self.new_songs
                    .receive(request, songs, &self.tracks, reviewing);
                // The first song waits for the user to press play.
                if before.is_some() {
                    self.play_open_song_unless(before);
                }
            }
            Event::RatingUndone { request, .. } => {
                self.suggested_answer_saved(request);
                self.rating_changed();
            }
            Event::RatedTogether { .. }
            | Event::RatingsUndone { .. } => self.rating_changed(),
            Event::Playback(event) => self.playback_happened(event),
            Event::Media(command) => self.answer_media(command),
            Event::Suggestions {
                request,
                suggestions,
                ..
            } => self.closest_to_tag_found(request, suggestions),
            Event::Labeled { request, outcome } => {
                self.suggested_answer_saved(request);
                self.labeled(outcome)
            }
            Event::Playlists { request, playlists } => self.playlists.receive(request, playlists),
            Event::Marked { request, outcome } => {
                self.genre_writes.write_queued();
                self.marked(request, outcome)
            }
            Event::Unmarked {
                label, withdrawn, ..
            } => {
                self.genre_writes.write_queued();
                self.inform(format!(
                    "No playlist teaches {label} now. {} no longer tagged {label}.",
                    match withdrawn {
                        1 => "1 song is".into(),
                        count => format!("{} are", songs(count)),
                    }
                ));
                self.refresh_after_catalog_change();
                self.refresh_sources();
            }
            Event::Standing { request, standing } => self.standing_reviewed(request, standing),
            Event::ImportToReview {
                playlists,
                genres,
                examples_needed,
                ..
            } => self.import_to_review(playlists, genres, examples_needed),
            Event::ImportReviewed { .. } => self.import_reviewed(),
            Event::WaitingChanges {
                request,
                changes,
                blocked_by,
            } => self.changes_listed(request, changes, blocked_by),
            Event::HomeChosen { report, .. } => self.home_chosen(&report),
            Event::SetSent { name, .. } => self.set_sent(&name),
            Event::SetOpened {
                request,
                entries,
                folders,
                set,
                names,
            } => self.set_opened(request, entries, folders, set, names),
            Event::SetsArranged {
                request,
                entries,
                folders,
            } => self.sets_arranged(request, entries, folders),
            Event::SetSaved { .. } => {}
            Event::NextSongsRanked {
                request,
                key,
                ranked,
            } => self.next_songs_ranked(request, key, ranked),
            Event::SoundTerms { request, terms } => self.sounds.receive_terms(request, terms),
            Event::SoundSongs { request, songs } => self.sounds.receive_songs(request, songs),
            Event::SoundChanged { .. } => self.sound_changed(),
            Event::SongDetails { request, details } => self.song_details_arrived(request, details),
            Event::SettingsRead { request, facts } => self.settings_read(request, facts),
            Event::RedoRequested { .. } => self.update_library(),
            Event::BpmWritesQueued { songs, .. } => self.bpm_writes_queued(songs),
            Event::Error { request, error } => self.query_failed(request, error),
            Event::TagRenamed { from, to, .. } => self.tag_renamed(&from, to),
            Event::TagDeleted { tag, songs, .. } => self.tag_deleted(&tag, songs),
            Event::WritingGenres { songs } => self.inform(format!(
                "Writing tags into the genre of {songs} songs' files…"
            )),
            Event::GenresWritten { report } => self.genres_written(report),
            Event::GenreWritesFailed { error } => {
                self.warn(format!("Could not write tags into genres: {error:#}"))
            }
            Event::JobProgress { update, .. } => {
                if let Some(job) = &mut self.running_job {
                    job.record(update);
                }
            }
            Event::JobFinished { report, .. } => {
                self.job_reported(&report);
                self.end_job();
            }
            Event::JobCancelled { .. } => {
                self.job_ended_early(None);
                self.end_job();
            }
            Event::JobFailed { error, .. } => {
                self.job_ended_early(Some(describe(&error)));
                self.end_job();
            }
            Event::Updating { check } => self.learning = Learning::Updating(check),
            Event::Updated { .. } => {
                self.learning = Learning::Updated;
                self.genre_writes.write_queued();
                self.refresh_tracks();
                self.refresh_readiness();
                self.refresh_sources();
            }
            Event::UpdateStopped => self.learning = Learning::Waiting,
            Event::UpdateFailed { error } => self.learning = Learning::Failed(describe(&error)),
            Event::ModelFilesMissing { names } => self.model_files_missing(names),
            Event::ModelFileProgress { name, progress } => self.models.progressed(name, progress),
            Event::ModelFileDownloaded { name } => self.model_file_downloaded(name),
            Event::ModelDownloadFailed { name, error } => {
                self.models.failed(name, describe(&error))
            }
            Event::ModelsUnreachable { error } => self.warn(describe(&error)),
        }
        self.rebuild_shown();
    }

    fn labeled(&mut self, outcome: LabelOutcome) {
        let (LabelOutcome::Assigned { track_id, .. } | LabelOutcome::Rated { track_id, .. }) =
            outcome;
        self.new_songs.rated_elsewhere(track_id);
        self.rating_changed();
    }

    fn rating_changed(&mut self) {
        self.refresh_selected_details();
        self.updates.send(UpdateSignal::Rated);
        self.genre_writes.write_queued();
        self.refresh_tracks();
    }

    fn playback_happened(&mut self, event: PlaybackEvent) {
        self.player.apply(&event);
        match event {
            PlaybackEvent::Outputs(outputs) => self.outputs_listed(outputs),
            PlaybackEvent::PlayingThrough(in_use) => self.playing_through(in_use),
            PlaybackEvent::CouldNotPlay { reason, .. } => {
                self.notices.push(Notice::Error(reason.to_string()))
            }
            PlaybackEvent::OutputLost { reason } => {
                self.notices
                    .push(Notice::Error(format!("{reason}. Playback is paused.")));
            }
            _ => {}
        }
    }

    fn match_names(&mut self) {
        let sound_tags = self.sounds.saved_terms();
        self.search
            .match_names(&self.names, &self.tracks, &sound_tags);
    }

    /// Every song in a set: the open set as it is now, others as last read.
    fn songs_in_sets(&self) -> std::collections::HashSet<TrackId> {
        let open = self.set.set();
        let others = self
            .set
            .entries()
            .iter()
            .filter(|entry| Some(entry.id) != open.map(|set| set.id))
            .flat_map(|entry| entry.songs.iter().copied());
        others
            .chain(open.into_iter().flat_map(|set| set.songs()))
            .collect()
    }

    fn rebuild_name_rows(&mut self) {
        let beside = self.set.set().filter(|_| matches!(self.navigation.current(), Area::Set(_)));
        let fit = |song| self.suggestion_fit(song);
        let beside = beside.map(|set| names::BesideSet {
            set,
            compared: self.compared_song(),
            fit: &fit,
        });
        self.name_rows = names::name_rows(
            self.search.names(),
            &self.tracks,
            self.set.entries(),
            beside.as_ref(),
        );
    }

    fn rebuild_shown(&mut self) {
        self.tracks.songs_in_sets(self.songs_in_sets());
        self.rebuild_name_rows();
        self.ask_for_ranking();
        self.shown = match self.comparison() {
            Some(comparison) => Arc::new(match self.search.hits() {
                Some(hits) => comparison.within_search(&self.tracks.within_filter(hits)),
                None => {
                    let set = self.set.set().expect("comparing needs a set");
                    comparison.across_library(self.tracks.shown(), set)
                }
            }),
            None => shown_tracks_of(&self.tracks, &self.search),
        };
    }

    fn marked(&mut self, request: RequestId, outcome: MarkOutcome) {
        if self.draft_owns(request) {
            return self.draft_playlist_marked(outcome);
        }
        self.teacher_marked(outcome);
    }

    fn query_failed(&mut self, request: RequestId, error: anyhow::Error) {
        let message = describe(&error);
        if self.playlists.owns(request) {
            self.playlists.fail(request, message);
            return;
        }
        if self.suggestions_failed(request) {
            return;
        }
        if let Some(draft) = self.tag_draft.as_mut() {
            draft.failed(request);
        }
        self.adding_teacher_failed(request);
        self.import_review_failed(request);
        if self.confirmation_failed(request) {
            self.refresh_tracks();
        }
        if self.search.owns(request) {
            self.search.fail();
        }
        if self.sounds.owns(request) {
            self.sounds.fail();
        }
        self.notices.push(Notice::Error(message));
    }

    /// A job may have changed any track or playlist, so both are fetched again.
    fn end_job(&mut self) {
        self.keep_warnings();
        self.running_job = None;
        self.refresh_after_catalog_change();
        self.refresh_readiness();
        self.refresh_sources();
        self.sync_if_wanted();
    }

    fn refresh_after_catalog_change(&mut self) {
        self.refresh_tracks();
        self.refresh_playlists();
    }

    fn inform(&mut self, message: String) {
        self.notices.push(Notice::Info(message));
    }

    fn warn(&mut self, message: String) {
        self.notices.push(Notice::Error(message));
    }

    /// Files that could not be written are tried again on the next sync.
    fn genres_written(&mut self, report: GenreWriteReport) {
        let Some(first) = report.failed.first() else {
            return;
        };
        let files = match report.failed.len() {
            1 => format!("The genre of {} could not be written", first.path.display()),
            count => format!("The genre of {count} files could not be written"),
        };
        self.warn(format!(
            "{files}. Your tags are kept, and it is tried again on the next sync."
        ));
    }

    fn take_request_id(&mut self) -> RequestId {
        RequestId(self.take_id())
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

/// Search hits while a search is active, otherwise the library, within the
/// tag filter either way.
fn shown_tracks_of(tracks: &TrackList, search: &Search) -> Arc<Vec<ListedTrack>> {
    match search.hits() {
        Some(hits) => tracks.within_filter(hits),
        None if search.is_active() => Arc::default(),
        None => tracks.shown().clone(),
    }
}

#[cfg(test)]
mod playing_tests;
#[cfg(test)]
mod search_rows_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, report_ranking};

    /// A state whose workers run on empty in-memory libraries. Their events
    /// go unread, but the inbox stays open: a worker stops once it closes.
    pub(super) fn state() -> LibraryState {
        let (events, inbox) = flume::unbounded();
        std::mem::forget(inbox);
        let library = || curria::Library::in_memory().unwrap();
        LibraryState::new(
            QueryWorker::spawn(library(), events.clone()),
            JobWorker::spawn(library(), events.clone()),
            UpdateWorker::spawn(
                library(),
                events.clone(),
                crate::workers::UpdateTiming::default(),
            ),
            GenreWriteWorker::spawn(library(), events.clone()),
            PlaybackWorker::spawn(events.clone(), None),
            ModelDownloadWorker::spawn(events),
        )
    }

    pub(super) fn with_tracks(state: &mut LibraryState, tracks: Vec<ListedTrack>) {
        state.tracks.awaiting(RequestId(1));
        state.apply(Event::Tracks {
            request: RequestId(1),
            tracks,
        });
    }

    /// A state with songs 1 to 4 and an open set of songs 1 and 2, song 1
    /// selected.
    pub(super) fn state_with_set() -> LibraryState {
        let mut state = state();
        with_tracks(&mut state, (1..=4).map(|id| listed(id, &[])).collect());
        let mut set = curria::sets::Set::new(curria::sets::SetId(1), "Friday");
        set.place(TrackId(1), curria::sets::Place::new(0, 0))
            .unwrap();
        set.place(TrackId(2), curria::sets::Place::new(0, 1))
            .unwrap();
        state.set.awaiting_for_test(RequestId(5));
        state.apply(Event::SetOpened {
            request: RequestId(5),
            entries: Vec::new(),
            folders: Vec::new(),
            set,
            names: Vec::new(),
        });
        state.open_area(Area::Set(curria::sets::SetId(1)));
        state.select_set_song(TrackId(1));
        state
    }

    fn answer_ranking(state: &mut LibraryState, fits: &[(i64, u8)]) {
        let (request, key) = state.set.ranking_asked.expect("a ranking was asked for");
        let ranked = fits
            .iter()
            .map(|&(id, fit)| curria::sets::RankedSong {
                id: TrackId(id),
                fit,
            })
            .collect();
        state.apply(Event::NextSongsRanked {
            request,
            key,
            ranked,
        });
    }

    #[test]
    fn choosing_between_asks_for_songs_to_go_between_the_selected_song_and_the_next() {
        let mut state = state_with_set();
        answer_ranking(&mut state, &[(3, 80), (4, 40)]);

        state.choose_between(true);

        let (_, key) = state
            .set
            .ranking_asked
            .expect("a new ranking was asked for");
        assert_eq!(
            key,
            RankingKey {
                selected: TrackId(1),
                next: Some(TrackId(2))
            }
        );
    }

    #[test]
    fn suggestions_beside_the_set_come_best_fit_first_with_their_fit() {
        let mut state = state_with_set();

        answer_ranking(&mut state, &[(4, 90), (3, 60)]);

        let shown: Vec<_> = state
            .shown_tracks()
            .iter()
            .map(|l| l.track.id().0)
            .collect();
        assert_eq!(shown, [4, 3]);
        assert_eq!(state.suggestion_fit(TrackId(3)), Some(60));
    }

    #[test]
    fn library_lists_every_song_whatever_is_selected_in_a_set() {
        let mut state = state_with_set();
        answer_ranking(&mut state, &[(4, 90)]);
        state.choose_direction(Some(curria::sets::Direction::Calmer));

        state.open_area(Area::Library);

        assert_eq!(state.shown_tracks().len(), 4);
        assert!(!state.is_comparing());
    }

    #[test]
    fn returning_to_a_set_brings_its_suggestions_back() {
        let mut state = state_with_set();
        answer_ranking(&mut state, &[(4, 90), (3, 60)]);
        state.open_area(Area::Library);

        state.open_area(Area::Set(curria::sets::SetId(1)));

        let shown: Vec<_> = state.shown_order().iter().map(|song| song.0).collect();
        assert_eq!(shown, [4, 3]);
    }

    #[test]
    fn a_search_survives_visiting_another_area() {
        let mut state = state();
        with_tracks(&mut state, vec![listed(1, &[]), listed(2, &[])]);
        state.search.awaiting(RequestId(2), "dark".into());
        state.search.receive(
            RequestId(2),
            report_ranking(&state.tracks, &[2]),
            &state.tracks,
        );
        state.rebuild_shown();

        state.open_area(Area::Tags);
        state.open_area(Area::Library);

        let shown: Vec<_> = state
            .shown_tracks()
            .iter()
            .map(|listed| listed.track.id().0)
            .collect();
        assert_eq!(shown, vec![2]);
        assert_eq!(state.search().query(), "dark");
    }

    #[test]
    fn a_song_keeps_playing_while_another_area_is_open() {
        let mut state = state();
        with_tracks(&mut state, vec![listed(1, &[])]);
        let path = "/music/1.mp3".to_string();
        state.play(TrackId(1), 0.0, SongOrder::default());
        state.apply(Event::Playback(PlaybackEvent::Started {
            path,
            duration_secs: Some(200.0),
            from_secs: 0.0,
        }));

        state.open_area(Area::Sources);

        assert!(state.player().is_playing());
    }

    #[test]
    fn search_hits_are_shown_within_the_tag_filter() {
        let mut state = state();
        with_tracks(
            &mut state,
            vec![
                listed(1, &["techno"]),
                listed(2, &["house"]),
                listed(3, &["techno"]),
            ],
        );
        state.search.awaiting(RequestId(2), "dark".into());
        state.search.receive(
            RequestId(2),
            report_ranking(&state.tracks, &[2, 3, 1]),
            &state.tracks,
        );

        state.filter_by_label(Some("techno".into()));

        let shown: Vec<_> = state
            .shown_tracks()
            .iter()
            .map(|listed| listed.track.id().0)
            .collect();
        assert_eq!(shown, vec![3, 1]);
    }

    fn a_backup() -> curria::backups::Backup {
        curria::backups::Backup {
            path: "/backups/library-000000000000001.db".into(),
            made_at: std::time::UNIX_EPOCH,
            size_bytes: 1,
        }
    }

    #[test]
    fn restoring_is_refused_while_a_job_runs() {
        let mut state = state();
        state.back_up_library();

        state.ask_to(Confirming::Restore(a_backup()));

        assert_eq!(state.settings().confirming(), None);
    }

    #[test]
    fn deleting_the_library_waits_for_the_user_to_confirm() {
        let mut state = state();

        state.ask_to(Confirming::DeleteLibrary);

        assert_eq!(
            state.settings().confirming(),
            Some(&Confirming::DeleteLibrary)
        );
        assert!(state.running_job().is_none());
    }

    #[test]
    fn confirming_starts_the_deletion() {
        let mut state = state();
        state.ask_to(Confirming::DeleteLibrary);

        state.confirm();

        assert_eq!(
            state.running_job().map(|job| &job.kind),
            Some(&JobKind::DeleteLibrary)
        );
    }

    #[test]
    fn cancelling_changes_nothing() {
        let mut state = state();
        state.ask_to(Confirming::DeleteLibrary);

        state.cancel_confirming();

        assert_eq!(state.settings().confirming(), None);
        assert!(state.running_job().is_none());
    }

    #[test]
    fn analyzing_again_estimates_about_a_tenth_of_a_second_a_song() {
        let mut state = state();

        state.ask_to(Confirming::AnalyzeAgain { songs: 600 });

        let estimate = state.settings().confirming().and_then(Confirming::estimate);
        assert_eq!(estimate, Some(std::time::Duration::from_secs(66)));
    }

    #[test]
    fn listening_again_estimates_a_second_a_song() {
        let estimate = Confirming::ListenAgain { songs: 600 }.estimate();

        assert_eq!(estimate, Some(std::time::Duration::from_secs(600)));
    }

    #[test]
    fn confirming_to_analyze_again_starts_the_update_once_recorded() {
        let mut state = state();
        state.ask_to(Confirming::AnalyzeAgain { songs: 600 });
        state.confirm();
        assert!(state.running_job().is_none());

        state.apply(Event::RedoRequested { request: RequestId(1) });

        assert_eq!(state.running_job().map(|job| &job.kind), Some(&JobKind::Update));
    }

    #[test]
    fn queued_bpms_are_said_to_wait_in_sources() {
        let mut state = state();

        state.apply(Event::BpmWritesQueued { request: RequestId(1), songs: 322 });

        let notices = state.take_notices();
        assert_eq!(notices, vec![Notice::Info("322 BPMs wait in Sources for your approval.".into())]);
    }

    #[test]
    fn confirming_to_listen_again_starts_the_update_once_recorded() {
        let mut state = state();
        state.ask_to(Confirming::ListenAgain { songs: 600 });
        state.confirm();

        state.apply(Event::RedoRequested { request: RequestId(1) });

        assert_eq!(state.running_job().map(|job| &job.kind), Some(&JobKind::Update));
    }

    #[test]
    fn cancelling_listening_again_starts_nothing() {
        let mut state = state();
        state.ask_to(Confirming::ListenAgain { songs: 600 });

        state.cancel_confirming();

        assert_eq!(state.settings().confirming(), None);
        assert!(state.running_job().is_none());
    }

    #[test]
    fn analyzing_again_is_refused_while_an_update_runs() {
        let mut state = state();
        state.update_library();

        state.ask_to(Confirming::AnalyzeAgain { songs: 600 });

        assert_eq!(state.settings().confirming(), None);
    }

    #[test]
    fn deleting_models_is_refused_while_they_download() {
        let mut state = state();
        state.apply(Event::ModelFilesMissing {
            names: vec!["encoder.onnx"],
        });

        state.ask_to(Confirming::DeleteModels);

        assert_eq!(state.settings().confirming(), None);
    }

    #[test]
    fn a_refused_readiness_value_says_why() {
        let mut state = state();
        let dir = std::env::temp_dir().join(format!("curria-settings-{}", std::process::id()));
        state.keep_settings_in(dir.join("config.toml"));

        let refusal = state.save_readiness(
            curria::infra::readiness_setting::ReadinessSetting::SeparabilityFloor,
            "1.5",
        );

        assert_eq!(refusal, Err("must be between 0 and 1".to_string()));
    }

    pub(super) fn titled(id: i64, title: &str, intensity: f32) -> ListedTrack {
        let mut song = listed(id, &[]);
        song.track.tags.title = Some(title.to_string());
        song.intensity = Some(curria::IntensityCurve::new(
            [intensity; curria::features::INTENSITY_PARTS],
        ));
        song
    }

    fn named_songs(state: &LibraryState) -> Vec<&NamedSong> {
        state
            .name_rows()
            .iter()
            .filter_map(|row| match row {
                NameRow::Song(song) => Some(song.as_ref()),
                NameRow::Set(_) => None,
            })
            .collect()
    }

    #[test]
    fn songs_are_found_by_name_before_any_sound_search() {
        let mut state = state();
        with_tracks(&mut state, vec![titled(1, "Orion II", 0.5), titled(2, "Dusk", 0.5)]);

        state.type_query("orion".into());

        let found: Vec<_> = named_songs(&state)
            .iter()
            .map(|song| song.listed.track.id())
            .collect();
        assert_eq!(found, [TrackId(1)]);
    }

    #[test]
    fn choosing_name_changes_what_is_shown_without_searching_again() {
        let mut state = state();
        with_tracks(&mut state, vec![titled(1, "Sunday Drums", 0.5)]);
        state.search_for("sunday drums".into());

        state.choose_scope(Scope::Name);

        assert_eq!(state.search().scope(), Scope::Name);
        assert!(state.search().is_pending());
    }

    #[test]
    fn a_name_match_beside_a_set_is_listed_though_it_does_not_fit() {
        let mut state = state_with_set();
        with_tracks(
            &mut state,
            vec![titled(1, "Opening", 60.0), titled(2, "Next", 60.0), titled(3, "Orion II", 20.0)],
        );
        state.open_area(Area::Set(curria::sets::SetId(1)));
        state.select_set_song(TrackId(1));
        state.choose_direction(Some(curria::sets::Direction::MoreIntense));

        state.type_query("orion".into());

        let songs = named_songs(&state);
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].direction, Some(curria::sets::Direction::Calmer));
    }

    #[test]
    fn a_name_match_already_in_the_set_is_marked_with_its_place() {
        let mut state = state_with_set();
        with_tracks(
            &mut state,
            vec![titled(1, "Opening", 0.5), titled(2, "Orion", 0.5), titled(3, "Dusk", 0.5)],
        );
        state.open_area(Area::Set(curria::sets::SetId(1)));

        state.type_query("orion".into());

        assert_eq!(named_songs(&state)[0].song_in_set, Some(2));
    }
}

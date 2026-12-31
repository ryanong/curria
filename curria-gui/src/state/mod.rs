//! What the window shows, kept current from worker events. Views read it
//! and ask it to send commands; they never touch a `Library`. Nothing here
//! depends on the toolkit.

mod add_choices;
mod adding_songs;
mod answer_key;
mod answering_suggestions;
mod answers;
mod apply_event;
mod approvals;
mod artist_summary;
mod bpm_offers;
mod clock;
mod counts;
mod creating_tag;
mod filtering;
#[cfg(test)]
mod filtering_tests;
mod finding_sound;
mod hiding_songs;
mod ignored_genres;
mod import_review;
mod job_status;
mod jobs;
mod learning;
mod media;
mod model_download;
mod names;
mod narrowed_library;
#[cfg(test)]
mod narrowed_library_tests;
mod narrowing;
mod navigation;
mod new_songs;
mod next_songs;
mod notices;
mod player;
mod playing;
#[cfg(test)]
mod playing_tests;
mod playlists;
mod rating;
mod review_action;
mod reviewed_song;
mod reviewing;
mod row_key;
mod search;
mod search_reasons;
#[cfg(test)]
mod search_rows_tests;
mod selection;
mod set_panel;
#[cfg(test)]
mod set_reread_tests;
mod set_view;
mod settings;
#[cfg(test)]
mod settings_tests;
mod shortcuts;
mod shown_songs;
mod sidebar;
mod song_filters;
mod song_panel;
mod song_tempo;
mod sound_line;
mod sounds;
mod sources;
mod suggestion_list;
mod tag_change;
mod tag_colours;
mod tag_draft;
mod tag_outcome;
mod tag_readiness;
mod tag_songs;
mod tag_standing;
mod tag_tabs;
#[cfg(test)]
mod tag_tabs_tests;
mod tap_tempo;
mod teaching_playlists;
#[cfg(test)]
pub(crate) mod test_tracks;
#[cfg(test)]
mod tests;
mod track_list;
mod track_row;
mod update_steps;
mod upkeep;
mod what_next;
#[cfg(test)]
mod what_next_tests;

use std::sync::Arc;

use curria::{ListedTrack, TrackOrder};

pub use add_choices::{AddChoice, AddTo};
pub use answer_key::AnswerKey;
pub use answers::{Answer, tag_to_add};
pub use approvals::{Approvals, ChangeRow, describe_change};
pub use artist_summary::{ArtistSummary, SetUse};
pub use bpm_offers::{BpmOfferLine, bpm_offer_lines};
pub use counts::{counted, ordinal, songs, with_thousands};
use finding_sound::SoundFinder;
pub use ignored_genres::IgnoredGenre;
pub use import_review::{ImportDecisions, ImportReview, ReviewItem, ReviewStep, UseAs};
pub use job_status::{RunningJob, can_stop, job_name, roughly, time_left_words};
pub use learning::Learning;
pub use model_download::{FileState, ModelDownload, ModelFileRow, size};
pub use names::{NameRow, NamedSong, fit_words, set_length_words};
pub use narrowing::Narrowing;
pub use navigation::{Area, Navigation};
pub use new_songs::{Confirmation, NewSongs};
pub use next_songs::{Ranking, RankingKey};
pub use notices::{Notice, describe};
pub use player::{Loaded, Player, SongOrder, position_of_click};
pub use playlists::Playlists;
pub use review_action::{KeyPress, ReviewAction};
pub use reviewed_song::{ReviewedSong, Standing};
pub use row_key::RowKey;
pub use search::{Scope, Search};
pub use search_reasons::{LeftOut, without_unwanted};
pub use selection::SoundSwitch;
pub use set_panel::{Landing, SetPanel};
pub use set_view::{Moment, SectionView, SetSong, SetView, SongName, TagRun};
pub use settings::{Confirming, OutputChoice, Redo, Settings, SettingsFacts};
pub use song_filters::{
    BpmChoice, BpmFilter, BpmRange, FilterKind, FittedTo, KeyFilter, LengthFilter, SongFilters,
    TagFilter, TagMatch, close_words,
};
pub use song_panel::{Likeness, SongPanel, percent, personal_suggestions, sound_suggestions};
pub use sound_line::{LineChange, SoundLine};
pub use sounds::Sounds;
pub use sources::{HomeFolders, Sources, tilde};
pub use tag_change::TagChange;
pub use tag_colours::TagColours;
pub use tag_draft::{TagDraft, TagStep, TeachWay};
pub use tag_songs::answer_for;
pub use tag_standing::{NextStep, SongCount, TagStanding, TagStatus};
pub use tag_tabs::TagTab;
pub use tap_tempo::TapTempo;
pub use teaching_playlists::{NewTeacher, Teacher, TeacherChange};
pub use track_list::TrackList;
pub use track_row::{RowTag, SHAPE_PARTS, Suggestion, TrackRow};
pub use update_steps::{StepRow, StepState};
pub use what_next::WhatNext;

pub use sidebar::{
    FoundNames, FoundSet, MoveTarget, ShelfRow, Shelved, SidebarChoice, SidebarView,
};

use tag_readiness::TagReadiness;
use tag_tabs::TagTabs;

use crate::workers::{
    GenreWriteWorker, JobWorker, ModelDownloadWorker, PlaybackWorker, QueryCommand, QueryWorker,
    RequestId, UpdateSignal, UpdateWorker,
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
    /// The text encoder is loaded, so a search cannot start a download.
    is_search_ready: bool,
    shown: Arc<Vec<ListedTrack>>,
    /// Every song's and set's name, folded for name search.
    names: names::NameIndex,
    /// The name matches the list shows, within the filters.
    name_rows: Vec<NameRow>,
    tag_colours: TagColours,
    ignored_genres: Vec<String>,
    player: Player,
    /// The list played last that hidden songs play in too: a set, or the
    /// hidden songs.
    hidden_play_in: Option<SongOrder>,
    tag_tabs: TagTabs,
    tag_change: TagChange,
    new_songs: NewSongs,
    tag_readiness: TagReadiness,
    tag_draft: Option<TagDraft>,
    /// Tells the latest draft from those before it.
    tag_draft_id: u64,
    playlists: Playlists,
    sources: Sources,
    sounds: Sounds,
    sound_finder: SoundFinder,
    models: ModelDownload,
    import_review: Option<ImportReview>,
    /// The sound tags there were when the import review opened.
    sound_tags_before_import: Vec<String>,
    import_request: Option<RequestId>,
    running_job: Option<RunningJob>,
    /// A playlist was chosen to teach a tag, and its songs are still to be read.
    sync_is_wanted: bool,
    learning: Learning,
    set: SetPanel,
    adding: add_choices::AddingFacts,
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
            is_search_ready: false,
            shown: Arc::default(),
            names: names::NameIndex::default(),
            name_rows: Vec::new(),
            tag_colours: TagColours::default(),
            ignored_genres: Vec::new(),
            player: Player::default(),
            hidden_play_in: None,
            tag_tabs: TagTabs::default(),
            tag_change: TagChange::default(),
            new_songs: NewSongs::default(),
            tag_readiness: TagReadiness::default(),
            tag_draft: None,
            tag_draft_id: 0,
            playlists: Playlists::default(),
            sources: Sources::default(),
            sounds: Sounds::default(),
            sound_finder: SoundFinder::default(),
            models: ModelDownload::default(),
            import_review: None,
            sound_tags_before_import: Vec::new(),
            import_request: None,
            running_job: None,
            sync_is_wanted: false,
            learning: Learning::default(),
            adding: Default::default(),
            set: SetPanel::default(),
            song_panel: SongPanel::default(),
            sidebar_file: None,
            settings: Settings::default(),
            notices: Vec::new(),
        }
    }

    pub fn tracks(&self) -> &TrackList {
        &self.tracks
    }

    pub fn navigation(&self) -> &Navigation {
        &self.navigation
    }

    pub fn tag_colours(&self) -> &TagColours {
        &self.tag_colours
    }

    pub fn playlists(&self) -> &Playlists {
        &self.playlists
    }

    pub fn learning(&self) -> &Learning {
        &self.learning
    }

    /// Notices not yet shown; the window shows each once.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    /// Fetch the list again; an older list still in flight is dropped.
    pub fn refresh_tracks(&mut self) {
        self.list_songs_again();
        let request = self.take_request_id();
        self.queries.send(QueryCommand::ListTags { request });
        let request = self.take_request_id();
        self.new_songs.awaiting(request);
        self.queries.send(QueryCommand::ListUnrated { request });
    }

    /// Fetch the songs alone, as when only what they carry has changed.
    fn list_songs_again(&mut self) {
        let request = self.take_request_id();
        self.tracks.awaiting(request);
        self.queries.send(QueryCommand::ListTracks {
            request,
            label: None,
            order: TrackOrder::Id,
        });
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
        self.count_sound_tags();
    }

    /// The user is working, so a check that waited for them to leave stops.
    pub fn user_is_active(&self) {
        self.updates.send(UpdateSignal::Active);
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

    fn take_request_id(&mut self) -> RequestId {
        RequestId(self.take_id())
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }
}

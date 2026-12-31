//! What the query worker can be asked.

use std::path::PathBuf;

use anyhow::Result;
use curria::catalog::{Fit, TrackId};
use curria::sets::{FolderId, Set, SetId};
use curria::song_tempo::BpmKind;
use curria::{
    AddedSong, ChangeId, ExistingExamples, HomeChange, HomeLocation, HomePlaylistId, SongTarget,
    TrackOrder,
};

use crate::state::{ImportDecisions, RankingKey, Redo};
use crate::workers::events::RequestId;

/// How far down its ranking a search goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SearchReach {
    /// The songs most like the query.
    #[default]
    Closest,
    /// Every song, for the window to narrow.
    EverySong,
}

/// A fast operation for the query worker.
pub enum QueryCommand {
    ListTracks {
        request: RequestId,
        label: Option<String>,
        order: TrackOrder,
    },
    Search {
        request: RequestId,
        query: String,
        reach: SearchReach,
    },
    /// Load the text encoder now, so the first search does not wait for it.
    PrepareSearch {
        request: RequestId,
    },
    /// The songs closest to a description, each song once.
    FindClosest {
        request: RequestId,
        description: String,
    },
    /// Different songs nobody has rated for a label, closest to its examples first.
    Suggest {
        request: RequestId,
        label: String,
    },
    Label {
        request: RequestId,
        path: String,
        label: String,
        fit: Option<u8>,
    },
    /// Take back the user's latest rating of a track's label.
    UndoRating {
        request: RequestId,
        track: TrackId,
        label: String,
    },
    ListUnrated {
        request: RequestId,
    },
    /// Rate a track for several labels, saving all of the ratings or none.
    RateTogether {
        request: RequestId,
        track: TrackId,
        ratings: Vec<(String, Fit)>,
    },
    /// Take back the user's latest rating of each of these labels.
    UndoRatings {
        request: RequestId,
        track: TrackId,
        labels: Vec<String>,
    },
    /// Rate tracks for one label, after taking back the latest rating of the
    /// `withdrawn` ones, saving all of it or none.
    RateTracks {
        request: RequestId,
        label: String,
        withdrawn: Vec<TrackId>,
        ratings: Vec<(TrackId, Fit)>,
    },
    ListTags {
        request: RequestId,
    },
    AssessReadiness {
        request: RequestId,
    },
    ListPlaylists {
        request: RequestId,
    },
    /// The library's file, its backups, and the models' size, for Settings.
    ReadSettings {
        request: RequestId,
    },
    /// Set the tempo of a song and its copies, or take it back with `None`.
    ChooseTempo {
        request: RequestId,
        song: TrackId,
        bpm: Option<u32>,
    },
    /// Queue a BPM change for each song with one of this kind to offer.
    QueueBpmWrites {
        request: RequestId,
        kind: BpmKind,
    },
    /// Ask the updates to measure every song again.
    RequestRedo {
        request: RequestId,
        redo: Redo,
    },
    MarkTrainingPlaylist {
        request: RequestId,
        playlist: HomePlaylistId,
        label: Option<String>,
        existing: Option<ExistingExamples>,
    },
    UnmarkTrainingPlaylist {
        request: RequestId,
        label: String,
    },
    RenameTag {
        request: RequestId,
        from: String,
        to: String,
    },
    DeleteTag {
        request: RequestId,
        tag: String,
    },
    UnignoreGenre {
        request: RequestId,
        token: String,
    },
    ReviewStanding {
        request: RequestId,
    },
    /// The playlists and genre tokens nobody has reviewed yet.
    ListImportReview {
        request: RequestId,
    },
    /// Apply what the user decided in the import review.
    ApplyImportReview {
        request: RequestId,
        decisions: ImportDecisions,
    },
    ListWaitingChanges {
        request: RequestId,
    },
    /// Keep a change to the home until the user approves it.
    QueueChange {
        request: RequestId,
        change: HomeChange,
    },
    DiscardChanges {
        request: RequestId,
        changes: Vec<ChangeId>,
    },
    ChooseHome {
        request: RequestId,
        home: ChosenHome,
    },
    /// The set the user built last, or a new one when there is none.
    OpenLatestSet {
        request: RequestId,
    },
    /// Queue the set as a new home playlist, waiting for approval.
    SendSet {
        request: RequestId,
        set: Set,
    },
    OpenSet {
        request: RequestId,
        set: SetId,
    },
    /// Start a set in a folder, or outside any, and open it.
    CreateSet {
        request: RequestId,
        name: String,
        folder: Option<FolderId>,
    },
    ArrangeSets {
        request: RequestId,
        change: FolderChange,
    },
    /// Delete a set and open the latest one left, or a new one.
    DeleteSet {
        request: RequestId,
        set: SetId,
    },
    /// Rank the songs not in a set by how well they follow one in it.
    RankNextSongs {
        request: RequestId,
        set: Set,
        key: RankingKey,
    },
    /// Copy a set and open the copy.
    DuplicateSet {
        request: RequestId,
        set: SetId,
    },
    /// Every set and folder, for the sidebar.
    ListSets {
        request: RequestId,
    },
    WhereToAdd {
        request: RequestId,
        song: TrackId,
    },
    AddSong {
        request: RequestId,
        song: TrackId,
        target: SongTarget,
    },
    UndoAdd {
        request: RequestId,
        added: AddedSong,
    },
    HideSong {
        request: RequestId,
        song: TrackId,
    },
    ShowSongAgain {
        request: RequestId,
        song: TrackId,
    },
    /// Store the set as it now is.
    SaveSet {
        request: RequestId,
        set: Set,
    },
    /// The saved sound tags, with song counts.
    CountSoundTags {
        request: RequestId,
    },
    /// The sounds to start from, with the songs closest to each.
    SuggestSounds {
        request: RequestId,
    },
    /// Every song beside a phrase. Tags nothing.
    FindSound {
        request: RequestId,
        phrase: String,
    },
    /// Every song beside a saved sound tag, to move its line.
    AdjustSound {
        request: RequestId,
        term: String,
    },
    SoundSongs {
        request: RequestId,
        term: String,
    },
    /// The songs not quite alike enough to have a sound tag.
    NearMisses {
        request: RequestId,
        term: String,
    },
    ChangeSound {
        request: RequestId,
        change: SoundChange,
    },
    /// When a song was added, its sound tags and its places in sets.
    SongDetails {
        request: RequestId,
        track: TrackId,
    },
}

/// What the user does to the folders sets are kept in.
#[derive(Debug, Clone, PartialEq)]
pub enum FolderChange {
    Create {
        name: String,
        parent: Option<FolderId>,
    },
    Rename {
        folder: FolderId,
        name: String,
    },
    Expand {
        folder: FolderId,
        is_expanded: bool,
    },
    MoveFolder {
        folder: FolderId,
        into: Option<FolderId>,
    },
    MoveSet {
        set: SetId,
        into: Option<FolderId>,
    },
    Delete {
        folder: FolderId,
    },
}

/// What the user does to a sound tag.
#[derive(Debug, Clone, PartialEq)]
pub enum SoundChange {
    Save {
        phrase: String,
        threshold: f32,
    },
    MoveLine {
        term: String,
        threshold: f32,
    },
    Remove {
        term: String,
    },
    Switch {
        term: String,
        track: TrackId,
        is_on: bool,
    },
    /// Let a song follow its likeness again.
    ClearSwitch {
        term: String,
        track: TrackId,
    },
}

/// The music library the user picked to keep curria in step with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChosenHome {
    InstalledRekordbox,
    InstalledTraktor,
    AppleMusic,
    Folders {
        music_dir: PathBuf,
        playlist_dir: PathBuf,
    },
}

impl ChosenHome {
    pub(super) fn location(self) -> Result<HomeLocation> {
        match self {
            Self::InstalledRekordbox => HomeLocation::installed_rekordbox(),
            Self::InstalledTraktor => HomeLocation::installed_traktor(),
            Self::AppleMusic => HomeLocation::apple_music(),
            Self::Folders {
                music_dir,
                playlist_dir,
            } => Ok(HomeLocation::PlaylistFiles {
                music_dir,
                playlist_dir,
            }),
        }
    }
}

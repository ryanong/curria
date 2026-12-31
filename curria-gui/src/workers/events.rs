use crate::state::RankingKey;
use crate::state::SongName;
use curria::catalog::TrackId;
use curria::catalog::rewrite_genres::GenreWriteReport;
use curria::sets::{RankedSong, Set, SetEntry, SetFolder};
use curria::{
    AddedSong, ApprovalReport, Check, ChooseHomeReport, DownloadProgress, FoundSound,
    HomePlaylistEntry, LabelOutcome, LibraryStanding, LibraryUpdateReport, ListedTrack,
    MarkOutcome, PendingGenre, PendingPlaylist, ReadinessAssessment, SearchReport, SongTarget,
    SoundSong, SoundTagCount, SuggestedSounds, Suggestions, SyncReport, UpdateReport, UpdateStep,
    UsedLatest, WaitingChange,
};

use crate::media::MediaCommand;
use crate::playback::PlaybackEvent;
use crate::state::SettingsFacts;
use curria::backups::Backup;

/// Identifies one query, so the UI can drop a result it no longer wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RequestId(pub u64);

/// Identifies one long-running job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct JobId(pub u64);

/// The songs that sound most like a description, or why there are none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClosestSongs {
    Found(Vec<TrackId>),
    /// No song can be searched yet.
    NoneHeard,
    /// The listening model cannot read the description.
    UnreadableWords,
}

/// Everything a worker reports back to the UI.
pub enum Event {
    Tracks {
        request: RequestId,
        tracks: Vec<ListedTrack>,
    },
    SearchResults {
        request: RequestId,
        report: SearchReport,
    },
    Suggestions {
        request: RequestId,
        label: String,
        suggestions: Suggestions,
    },
    Labeled {
        request: RequestId,
        outcome: LabelOutcome,
    },
    /// A rating was taken back; the pair has this fit again.
    RatingUndone {
        request: RequestId,
        track: TrackId,
        label: String,
    },
    /// The songs with no rating yet, most recently added first.
    Unrated {
        request: RequestId,
        songs: Vec<ListedTrack>,
    },
    /// A track was rated for several labels at once.
    RatedTogether {
        request: RequestId,
        track: TrackId,
    },
    /// Ratings made at once were taken back.
    RatingsUndone {
        request: RequestId,
        track: TrackId,
    },
    /// The different songs closest to a description, closest first.
    ClosestSongs {
        request: RequestId,
        closest: ClosestSongs,
    },
    /// Songs were rated for one label at once.
    TracksRated {
        request: RequestId,
        tracks: Vec<TrackId>,
    },
    /// How well the latest model knows each label.
    Readiness {
        request: RequestId,
        assessment: ReadinessAssessment,
        /// Examples a label needs before it can be measured.
        examples_needed: usize,
    },
    /// Every tag, in the order they were created.
    Tags {
        request: RequestId,
        tags: Vec<String>,
        /// Genre tokens the user chose not to make tags.
        ignored_genres: Vec<String>,
    },
    Playlists {
        request: RequestId,
        playlists: Vec<HomePlaylistEntry>,
    },
    Marked {
        request: RequestId,
        outcome: MarkOutcome,
    },
    Unmarked {
        request: RequestId,
        label: String,
        withdrawn: usize,
    },
    /// How up to date the library is.
    Standing {
        request: RequestId,
        standing: LibraryStanding,
    },
    /// What the import review offers.
    ImportToReview {
        request: RequestId,
        playlists: Vec<PendingPlaylist>,
        genres: Vec<PendingGenre>,
        examples_needed: usize,
    },
    ImportReviewed {
        request: RequestId,
    },
    /// The changes to the home that wait for approval.
    WaitingChanges {
        request: RequestId,
        changes: Vec<WaitingChange>,
        /// Why the home cannot be written right now, if so.
        blocked_by: Option<String>,
    },
    HomeChosen {
        request: RequestId,
        report: ChooseHomeReport,
    },
    /// The set waits in Sources to be approved.
    SetSent {
        request: RequestId,
        name: String,
    },
    /// Songs not in the set, best fit first, to follow a song in it.
    NextSongsRanked {
        request: RequestId,
        key: RankingKey,
        ranked: Vec<RankedSong>,
    },
    /// The set now open, and every set there is.
    SetOpened {
        request: RequestId,
        entries: Vec<SetEntry>,
        folders: Vec<SetFolder>,
        set: Set,
        /// What the catalogue calls each of the set's songs, even ones the
        /// library no longer has.
        names: Vec<SongName>,
    },
    SetSaved {
        request: RequestId,
    },
    /// A song was added to a set or tag; `added` is `None` when it was
    /// already there.
    SongAdded {
        request: RequestId,
        song: TrackId,
        target: SongTarget,
        added: Option<AddedSong>,
    },
    /// The user's tags and sets, latest first, and the sound tags the song has.
    WhereToAdd {
        request: RequestId,
        latest: UsedLatest,
        sounds: Vec<String>,
    },
    /// An added song was taken back, unless it had changed there since.
    AddUndone {
        request: RequestId,
        added: AddedSong,
        is_undone: bool,
    },
    SongHidden {
        request: RequestId,
        song: TrackId,
    },
    SongShownAgain {
        request: RequestId,
    },
    /// Every set and folder, after one was moved, made, named or deleted.
    SetsArranged {
        request: RequestId,
        entries: Vec<SetEntry>,
        folders: Vec<SetFolder>,
    },
    /// The saved sound tags, with song counts.
    SoundTagCounts {
        request: RequestId,
        counts: Vec<SoundTagCount>,
    },
    SoundsSuggested {
        request: RequestId,
        suggested: SuggestedSounds,
    },
    /// What a phrase, or a saved sound tag, finds.
    SoundFound {
        request: RequestId,
        found: FoundSound,
    },
    /// A sound tag's songs, most alike first.
    SoundSongs {
        request: RequestId,
        songs: Vec<SoundSong>,
    },
    /// The songs that just miss a sound tag, most alike first.
    NearMisses {
        request: RequestId,
        songs: Vec<SoundSong>,
    },
    SongDetails {
        request: RequestId,
        details: curria::SongDetails,
    },
    /// A sound tag was saved, moved, removed or switched for a song.
    SoundChanged {
        request: RequestId,
    },
    TagRenamed {
        request: RequestId,
        from: String,
        to: String,
    },
    /// A tag was deleted from the songs that had it.
    TagDeleted {
        request: RequestId,
        tag: String,
        songs: usize,
    },
    /// Many songs' files are having their genre written.
    WritingGenres {
        songs: usize,
    },
    /// Queued genres were written. Files that failed wait for the next sync.
    GenresWritten {
        report: GenreWriteReport,
    },
    GenreWritesFailed {
        error: anyhow::Error,
    },
    /// A query failed. The worker carries on with the next command.
    /// What Settings shows about the library, its backups and the models.
    SettingsRead {
        request: RequestId,
        facts: SettingsFacts,
    },
    /// A song's tempo was set or taken back.
    TempoChosen {
        request: RequestId,
    },
    /// This many BPM changes now wait for approval.
    BpmWritesQueued {
        request: RequestId,
        songs: usize,
    },
    /// A request to measure every song again is recorded.
    RedoRequested {
        request: RequestId,
    },
    Error {
        request: RequestId,
        error: anyhow::Error,
    },

    JobProgress {
        job: JobId,
        update: JobUpdate,
    },
    JobFinished {
        job: JobId,
        report: JobReport,
    },
    JobCancelled {
        job: JobId,
    },
    JobFailed {
        job: JobId,
        error: anyhow::Error,
    },

    Playback(PlaybackEvent),
    /// A media key, headphone button or Control Center asked for this.
    Media(MediaCommand),

    /// The text encoder is loaded: a search by sound no longer waits for it.
    SearchReady,

    /// The model files not on this computer, about to be downloaded in order.
    ModelFilesMissing {
        names: Vec<&'static str>,
    },
    ModelFileProgress {
        name: &'static str,
        progress: DownloadProgress,
    },
    ModelFileDownloaded {
        name: &'static str,
    },
    /// The download stopped at this file. The files after it wait too.
    ModelDownloadFailed {
        name: &'static str,
        error: anyhow::Error,
    },
    /// Where model files belong could not be found.
    ModelsUnreachable {
        error: anyhow::Error,
    },

    /// The model is being brought up to date with the ratings.
    Updating {
        check: Check,
    },
    Updated {
        report: Box<UpdateReport>,
    },
    /// The update gave way to a newer rating or the user's return. Nothing it
    /// did was kept.
    UpdateStopped,
    /// The update failed. The previous model stays in use.
    UpdateFailed {
        error: anyhow::Error,
    },
}

/// One progress report from a running job, as `curria::Progress` reports it.
#[derive(Debug, Clone, PartialEq)]
pub enum JobUpdate {
    /// An update went on to this step; the weights that follow are its own.
    Step(UpdateStep),
    Started {
        total_weight: u64,
    },
    Advanced {
        completed_weight: u64,
    },
    Note(String),
    Warning(String),
    Error(String),
}

/// What a finished job did.
pub enum JobReport {
    Updated(Box<LibraryUpdateReport>),
    Synced(SyncReport),
    Approved(ApprovalReport),
    BackedUp(Backup),
    /// The backup chosen is the library now; `safety` holds what it was.
    Restored {
        safety: Backup,
    },
    /// The library is empty now; `safety` holds what it was.
    LibraryDeleted {
        safety: Backup,
    },
    ModelsDeleted,
}

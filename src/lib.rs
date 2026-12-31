//! curria: DJ library classification and semantic search.
//!
//! A client opens a [`Library`] and drives it through the use cases below,
//! each returning a report rather than printing. The context modules hold
//! the domain types those reports carry. The desktop app is the main client.

pub mod add_song;
pub mod backups;
pub mod browsing;
pub mod catalog;
pub mod embedding;
pub mod features;
pub mod infra;
#[cfg(feature = "lab")]
pub mod lab;
mod library;
pub mod modeling;
pub mod search;
pub mod sets;
pub mod signal;
pub mod song_identity;
pub mod song_tempo;
pub mod sound_tags;
pub mod updating;

pub use library::Library;

pub use infra::config::Config;
pub use infra::paths::Paths;
pub use infra::progress::{NoProgress, Progress};

pub use add_song::{AddSong, AddedSong, AddedTo, SongTarget};
pub use browsing::{ListTracks, ListedTrack, SongDetails, TrackOrder, UsedLatest};
pub use catalog::approve_changes::{ApprovalReport, ApproveChanges, WrittenChange};
pub use catalog::choose_home::{ChooseHome, ChooseHomeReport};
pub use catalog::home::{
    HomeLocation, HomePlaylistId, HomeTrackId, PlaylistKind, ReadCounts, TrainingPlaylist,
    WriteReadiness,
};
pub use catalog::import_review::{PendingGenre, PendingPlaylist};
pub use catalog::label_track::{LabelOutcome, LabelTrack};
pub use catalog::list_home_playlists::{HomePlaylistEntry, ListHomePlaylists};
pub use catalog::mark_training_playlist::{ExistingExamples, MarkOutcome, MarkTrainingPlaylist};
pub use catalog::playlist_reviews::PlaylistChoice;
pub use catalog::playlists_from_folders::{FolderPlaylist, PlaylistsFromFolders};
pub use catalog::sync_library::{SyncLibrary, SyncReport};
pub use catalog::training_playlists::TrainingPlaylistChange;
pub use catalog::unmark_training_playlist::UnmarkTrainingPlaylist;
pub use catalog::unreadable_song::{UnreadableReason, UnreadableSong};
pub use catalog::waiting_changes::{ChangeId, HomeChange, WaitingChange, WaitingChanges};
pub use catalog::write_to_home::{PlaylistWrite, WriteReport, WriteToHome};
pub use embedding::audio_encoder::ListeningModelMissing;
pub use embedding::ingest_plan::{IngestPlan, UpgradeCost};
pub use embedding::ingest_tracks::{IngestReport, IngestTracks};
pub use embedding::model_files::{
    DownloadProgress, MODEL_CREDITS, ModelCredit, ModelFile, delete_all as delete_model_files,
    folder as model_files_folder, missing as missing_model_files, size_on_disk as model_files_size,
};
pub use embedding::text_encoder::{TextEncoder, UnreadableWords};
pub use features::analyze_plan::{AnalyzePlan, PlannedAnalysis};
pub use features::analyze_tracks::{AnalyzeReport, AnalyzeTracks};
pub use features::intensity::IntensityCurve;
pub use modeling::assess_readiness::{AssessReadiness, ReadinessAssessment};
pub use modeling::classify_tracks::{
    Attribution, ClassifyOptions, ClassifyReport, ClassifyTracks, Gate, StoredPrediction,
    TrackPredictions,
};
pub use modeling::errors::{ModelError, TrainingError};
pub use modeling::suggest_candidates::{SuggestCandidates, Suggestions};
pub use modeling::train_model::{Check, TrainModel, TrainOptions, TrainOutcome};
pub use modeling::update_model::{UpdateModel, UpdateReport};
pub use search::names::{FoldedName, NameHit, NameSearch, NameSubject, closest_names};
pub use search::query::{ParsedQuery, Unwanted};
pub use search::search_library::{SearchHit, SearchLibrary, SearchOutcome, SearchReport};
pub use sound_tags::find_sound::{
    AlikeSong, FindSound, FoundSound, SoundSongs, SuggestedSound, SuggestedSounds,
};
pub use sound_tags::membership::{
    GivenSound, MembershipChange, SongSound, SoundSong, SoundTagCount, SoundTags,
};
pub use sound_tags::usable_name::UnusableName;
pub use updating::library_standing::{LibraryStanding, ReviewStanding};
pub use updating::listen_to_songs::{ListenReport, Listener};
pub use updating::update_library::{
    LibraryUpdateReport, UpdateLibrary, UpdateProgress, UpdateStep,
};

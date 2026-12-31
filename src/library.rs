//! The entry point a client opens: one library database and its
//! configuration, with every use case reachable from it.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

use crate::add_song::AddSong;
use crate::backups::LibraryFiles;
use crate::browsing::{ListTracks, SongDetails, UsedLatest};
use crate::catalog::approve_changes::ApproveChanges;
use crate::catalog::choose_home::ChooseHome;
use crate::catalog::delete_tag::DeleteTag;
use crate::catalog::home::HomeRepository;
use crate::catalog::ignored_genres::IgnoredGenres;
use crate::catalog::import_review::ImportReview;
use crate::catalog::label_track::LabelTrack;
use crate::catalog::list_home_playlists::ListHomePlaylists;
use crate::catalog::mark_training_playlist::MarkTrainingPlaylist;
use crate::catalog::playlists_from_folders::PlaylistsFromFolders;
use crate::catalog::rename_tag::RenameTag;
use crate::catalog::rewrite_genres::RewriteGenres;
use crate::catalog::sync_library::SyncLibrary;
use crate::catalog::unmark_training_playlist::UnmarkTrainingPlaylist;
use crate::catalog::waiting_changes::{ChangeId, HomeChange, WaitingChanges};
use crate::catalog::write_to_home::WriteToHome;
use crate::catalog::{CatalogRepository, Fit, LabelRepository, TrackId};
use crate::embedding::ingest_tracks::IngestTracks;
use crate::embedding::repository::EmbeddingRepository;
use crate::features::analyze_tracks::AnalyzeTracks;
use crate::features::intensity_repository::IntensityRepository;
use crate::features::repository::FeatureRepository;
use crate::infra::config::{self, Config};
use crate::infra::db::Db;
use crate::infra::paths::Paths;
use crate::modeling::assess_readiness::AssessReadiness;
use crate::modeling::classify_tracks::ClassifyTracks;
use crate::modeling::readiness::ReadinessBar;
use crate::modeling::repository::ModelRepository;
use crate::modeling::scores::ScoreRepository;
use crate::modeling::suggest_candidates::SuggestCandidates;
use crate::modeling::train_model::TrainModel;
use crate::modeling::update_model::UpdateModel;
use crate::search::search_library::SearchLibrary;
use crate::sets::{FolderId, NextMode, RankNextSongs, RankedSong, Set, SetFolders, SetRepository};
use crate::sound_tags::find_sound::FindSound;
use crate::sound_tags::membership::SoundTags;
use crate::updating::library_standing::ReviewStanding;
use crate::updating::update_library::UpdateLibrary;

/// An open library.
///
/// Holds a single SQLite connection, so it is `Send` but not `Sync`: share it
/// across threads by moving it, not by reference.
pub struct Library {
    db: Db,
    config: Config,
    /// Read again whenever the readiness bar is needed, so a change made in
    /// Settings applies without reopening. None for an explicit config.
    config_file: Option<PathBuf>,
}

impl Library {
    /// Open the library at `paths`, loading its configuration file if present.
    pub fn open(paths: &Paths) -> Result<Self> {
        let mut library = Self::open_with(&paths.db, config::load(&paths.config)?)?;
        library.config_file = Some(paths.config.clone());
        Ok(library)
    }

    /// Open the database at `db_path` with an explicit configuration.
    /// `":memory:"` opens a private in-memory library.
    pub fn open_with(db_path: &Path, config: Config) -> Result<Self> {
        Ok(Self {
            db: Db::open(db_path)?,
            config,
            config_file: None,
        })
    }

    /// A private, empty in-memory library with the default configuration.
    pub fn in_memory() -> Result<Self> {
        Self::open_with(Path::new(":memory:"), Config::default())
    }

    /// Messages a schema migration produced while opening.
    pub fn migration_notices(&self) -> &[String] {
        self.db.migration_notices()
    }

    /// The library's file and its backups. Fails for an in-memory library.
    pub fn files(&self) -> Result<LibraryFiles> {
        let path = self
            .db
            .conn()
            .path()
            .filter(|path| !path.is_empty())
            .context("This library is not kept in a file")?;
        Ok(LibraryFiles::beside(Path::new(path)))
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// What a label must reach to count as ready, as configured now. A config
    /// file that no longer parses leaves the bar it had when the library opened.
    pub fn readiness_bar(&self) -> ReadinessBar {
        let reread = self
            .config_file
            .as_deref()
            .and_then(|file| config::load(file).ok());
        ReadinessBar::from(&reread.as_ref().unwrap_or(&self.config).readiness)
    }

    /// The underlying connection, for writes that span repositories.
    pub fn db(&self) -> &Db {
        &self.db
    }

    /// Ask the next updates to measure every song's features and intensity
    /// again, keeping the old results in use until each is redone.
    pub fn request_analysis_again(&self) -> Result<()> {
        crate::infra::reanalysis_requests::request(self.db.conn(), "analysis")
    }

    /// Ask the next updates to run the listening model on every song again.
    pub fn request_listening_again(&self) -> Result<()> {
        crate::infra::reanalysis_requests::request(self.db.conn(), "listening")
    }

    // ── Repositories ────────────────────────────────────────────────────

    pub fn catalog(&self) -> CatalogRepository<'_> {
        CatalogRepository::new(self.db.conn())
    }

    /// Ratings, suggestions and their history.
    pub fn labels(&self) -> LabelRepository<'_> {
        LabelRepository::new(self.db.conn())
    }

    /// The chosen home library and the training-playlist links.
    pub fn homes(&self) -> HomeRepository<'_> {
        HomeRepository::new(self.db.conn())
    }

    /// Genre tokens the user chose not to make tags.
    pub fn ignored_genres(&self) -> IgnoredGenres<'_> {
        IgnoredGenres::new(self.db.conn())
    }

    pub fn embeddings(&self) -> EmbeddingRepository<'_> {
        EmbeddingRepository::new(self.db.conn())
    }

    pub fn features(&self) -> FeatureRepository<'_> {
        FeatureRepository::new(self.db.conn())
    }

    /// The user's and measured tempos, the check that unlocks writing them,
    /// and the BPMs curria wrote.
    pub fn tempos(&self) -> crate::song_tempo::TempoRepository<'_> {
        crate::song_tempo::TempoRepository::new(self.db.conn())
    }

    /// Setting a song's tempo and taking that back.
    pub fn choose_tempo(&self) -> crate::song_tempo::ChooseTempo<'_> {
        crate::song_tempo::ChooseTempo::new(self.db())
    }

    pub fn queue_bpm_writes(&self) -> crate::song_tempo::QueueBpmWrites<'_> {
        crate::song_tempo::QueueBpmWrites::new(self.db())
    }

    pub fn measure_tempo(&self) -> crate::song_tempo::MeasureTempo<'_> {
        crate::song_tempo::MeasureTempo::new(self.db())
    }

    /// Each track's intensity over its length, for showing and comparing songs.
    pub fn intensity(&self) -> IntensityRepository<'_> {
        IntensityRepository::new(self.db.conn())
    }

    pub fn models(&self) -> ModelRepository<'_> {
        ModelRepository::new(self.db.conn())
    }

    pub fn scores(&self) -> ScoreRepository<'_> {
        ScoreRepository::new(self.db.conn())
    }

    /// The sets the user has built.
    pub fn sets(&self) -> SetRepository<'_> {
        SetRepository::new(self.db.conn())
    }

    /// The folders those sets are kept in.
    pub fn set_folders(&self) -> SetFolders<'_> {
        SetFolders::new(self.db.conn())
    }

    // ── Use cases ───────────────────────────────────────────────────────

    pub fn choose_home(&self) -> ChooseHome<'_> {
        ChooseHome::new(&self.db)
    }

    pub fn rename_tag(&self) -> RenameTag<'_> {
        RenameTag::new(&self.db)
    }

    pub fn delete_tag(&self) -> DeleteTag<'_> {
        DeleteTag::new(&self.db)
    }

    /// Bring songs' file genres in step with their tags.
    pub fn rewrite_genres(&self) -> RewriteGenres<'_> {
        RewriteGenres::new(&self.db)
    }

    /// The genres and playlists waiting to become tags, sets or ignored.
    pub fn import_review(&self) -> ImportReview<'_> {
        ImportReview::new(&self.db)
    }

    pub fn sync(&self) -> SyncLibrary<'_> {
        SyncLibrary::new(&self.db)
    }

    pub fn mark_training_playlist(&self) -> MarkTrainingPlaylist<'_> {
        MarkTrainingPlaylist::new(&self.db)
    }

    pub fn unmark_training_playlist(&self) -> UnmarkTrainingPlaylist<'_> {
        UnmarkTrainingPlaylist::new(&self.db)
    }

    pub fn write_to_home(&self) -> WriteToHome<'_> {
        WriteToHome::new(&self.db)
    }

    /// Changes to the home that wait for the user's approval.
    pub fn waiting_changes(&self) -> WaitingChanges<'_> {
        WaitingChanges::new(&self.db)
    }

    pub fn approve_changes(&self) -> ApproveChanges<'_> {
        ApproveChanges::new(&self.db)
    }

    pub fn list_home_playlists(&self) -> ListHomePlaylists<'_> {
        ListHomePlaylists::new(&self.db)
    }

    pub fn playlists_from_folders(&self) -> PlaylistsFromFolders<'_> {
        PlaylistsFromFolders::new(&self.db)
    }

    pub fn ingest(&self) -> IngestTracks<'_> {
        IngestTracks::new(&self.db)
    }

    /// Delete missing songs' results older than the current versions.
    pub fn clean_missing_results(&self) -> crate::song_identity::CleanMissingResults<'_> {
        crate::song_identity::CleanMissingResults::new(&self.db)
    }

    /// Recognise missing songs among new ones.
    pub fn match_songs(&self) -> crate::song_identity::MatchSongs<'_> {
        crate::song_identity::MatchSongs::new(&self.db)
    }

    pub fn analyze(&self) -> AnalyzeTracks<'_> {
        AnalyzeTracks::new(&self.db)
    }

    /// Training measures readiness against the configured bar.
    pub fn train(&self) -> TrainModel<'_> {
        TrainModel::new(&self.db, self.readiness_bar())
    }

    /// Training and suggestions brought up to date with the ratings.
    pub fn update_model(&self) -> UpdateModel<'_> {
        UpdateModel::new(&self.db, self.readiness_bar())
    }

    /// Every step that brings the library up to date, as one update.
    pub fn update(&self) -> UpdateLibrary<'_> {
        UpdateLibrary::new(&self.db, self.readiness_bar())
    }

    /// How up to date the library is.
    pub fn standing(&self) -> ReviewStanding<'_> {
        ReviewStanding::new(&self.db)
    }

    pub fn label_track(&self) -> LabelTrack<'_> {
        LabelTrack::new(&self.db)
    }

    /// Withdraw the user's latest rating of a track's label.
    pub fn undo_rating(&self, track_id: TrackId, label: &str) -> Result<Option<Fit>> {
        self.labels().undo_rating(track_id, label)
    }

    /// Start a set with the first sections in `folder`, or outside any
    /// folder, in one transaction.
    pub fn create_set(&self, name: &str, folder: Option<FolderId>) -> Result<Set> {
        let tx = self.db.transaction()?;
        let set = SetRepository::new(&tx).create(name)?;
        SetFolders::new(&tx).move_set(set.id, folder)?;
        tx.commit()?;
        Ok(set)
    }

    /// Songs not in `set`, best fit first, to follow `selected`.
    pub fn rank_next_songs(
        &self,
        set: &Set,
        selected: TrackId,
        mode: NextMode,
    ) -> Result<Vec<RankedSong>> {
        RankNextSongs::new(&self.db).run(set, selected, mode)
    }

    /// Delete a folder, moving the sets and folders in it to the one it was
    /// in, in one transaction.
    pub fn delete_set_folder(&self, folder: FolderId) -> Result<()> {
        let tx = self.db.transaction()?;
        SetFolders::new(&tx).delete(folder)?;
        tx.commit()?;
        Ok(())
    }

    /// A new set named after `set` and in its folder, with its sections and
    /// songs in order.
    pub fn duplicate_set(&self, set: &Set) -> Result<Set> {
        let tx = self.db.transaction()?;
        let sets = SetRepository::new(&tx);
        let created = sets.create(&format!("{} copy", set.name))?;
        let copy = Set::with_sections(created.id, &created.name, set.sections().to_vec());
        sets.replace(&copy)?;
        let folders = SetFolders::new(&tx);
        folders.move_set(copy.id, folders.folder_of(set.id)?)?;
        tx.commit()?;
        Ok(copy)
    }

    /// Store the set as it now is, in one transaction.
    pub fn save_set(&self, set: &Set) -> Result<()> {
        let tx = self.db.transaction()?;
        SetRepository::new(&tx).replace(set)?;
        tx.commit()?;
        Ok(())
    }

    /// Adding a song to a set or tag, and taking that back.
    pub fn add_song(&self) -> AddSong<'_> {
        AddSong::new(&self.db)
    }

    /// Queue the set as a new home playlist of its songs in order, to
    /// wait for approval. Sections are not sent: a home playlist is flat.
    pub fn send_set(&self, set: &Set) -> Result<ChangeId> {
        self.waiting_changes().queue(&HomeChange::CreatePlaylist {
            name: set.name.clone(),
            songs: set.songs().collect(),
        })
    }

    pub fn classify(&self) -> ClassifyTracks<'_> {
        ClassifyTracks::new(&self.db)
    }

    pub fn assess_readiness(&self) -> AssessReadiness<'_> {
        AssessReadiness::new(&self.db)
    }

    pub fn suggest_candidates(&self) -> SuggestCandidates<'_> {
        SuggestCandidates::new(&self.db)
    }

    /// Saved sound tags, which a song has by likeness or by hand.
    pub fn sound_tags(&self) -> SoundTags<'_> {
        SoundTags::new(&self.db)
    }

    /// The songs that sound like a phrase, before it is a sound tag.
    pub fn find_sound(&self) -> FindSound<'_> {
        FindSound::new(&self.db)
    }

    /// When the song was added, its sound tags and its places in sets.
    pub fn song_details(&self, track_id: TrackId) -> Result<SongDetails> {
        Ok(SongDetails {
            track_id,
            added_at: self.catalog().added_at(track_id)?,
            sounds: self.sound_tags().of_song(track_id)?,
            sets: self.sets().places_of(track_id)?,
        })
    }

    pub fn search(&self) -> SearchLibrary<'_> {
        SearchLibrary::new(&self.db)
    }

    /// Every tag and set, each kind with the one used latest first.
    pub fn used_latest(&self) -> Result<UsedLatest> {
        UsedLatest::read(&self.db)
    }

    pub fn list_tracks(&self) -> ListTracks<'_> {
        ListTracks::new(&self.db)
    }
}

//! The entry point a client opens: one library database and its
//! configuration, with every use case reachable from it.

use anyhow::Result;
use std::path::Path;

use crate::catalog::CatalogRepository;
use crate::catalog::find_duplicates::FindDuplicates;
use crate::catalog::import_library::ImportLibrary;
use crate::catalog::label_track::LabelTrack;
use crate::catalog::list_tracks::ListTracks;
use crate::embedding::ingest_tracks::IngestTracks;
use crate::embedding::repository::EmbeddingRepository;
use crate::features::analyze_tracks::AnalyzeTracks;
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
use crate::search::search_library::SearchLibrary;

/// An open library.
///
/// Holds a single SQLite connection, so it is `Send` but not `Sync`: share it
/// across threads by moving it, not by reference.
pub struct Library {
    db: Db,
    config: Config,
}

impl Library {
    /// Open the library at `paths`, loading its configuration file if present.
    pub fn open(paths: &Paths) -> Result<Self> {
        Self::open_with(&paths.db, config::load(&paths.config)?)
    }

    /// Open the database at `db_path` with an explicit configuration.
    /// `":memory:"` opens a private in-memory library.
    pub fn open_with(db_path: &Path, config: Config) -> Result<Self> {
        Ok(Self {
            db: Db::open(db_path)?,
            config,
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

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// The underlying connection, for writes that span repositories.
    pub fn db(&self) -> &Db {
        &self.db
    }

    // ── Repositories ────────────────────────────────────────────────────

    pub fn catalog(&self) -> CatalogRepository<'_> {
        CatalogRepository::new(self.db.conn())
    }

    pub fn embeddings(&self) -> EmbeddingRepository<'_> {
        EmbeddingRepository::new(self.db.conn())
    }

    pub fn features(&self) -> FeatureRepository<'_> {
        FeatureRepository::new(self.db.conn())
    }

    pub fn models(&self) -> ModelRepository<'_> {
        ModelRepository::new(self.db.conn())
    }

    pub fn scores(&self) -> ScoreRepository<'_> {
        ScoreRepository::new(self.db.conn())
    }

    // ── Use cases ───────────────────────────────────────────────────────

    pub fn import(&self) -> ImportLibrary<'_> {
        ImportLibrary::new(&self.db)
    }

    pub fn ingest(&self) -> IngestTracks<'_> {
        IngestTracks::new(&self.db)
    }

    pub fn analyze(&self) -> AnalyzeTracks<'_> {
        AnalyzeTracks::new(&self.db)
    }

    /// Training measures readiness against the configured bar.
    pub fn train(&self) -> TrainModel<'_> {
        TrainModel::new(&self.db, ReadinessBar::from(&self.config.readiness))
    }

    pub fn label_track(&self) -> LabelTrack<'_> {
        LabelTrack::new(&self.db)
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

    pub fn search(&self) -> SearchLibrary<'_> {
        SearchLibrary::new(&self.db)
    }

    pub fn list_tracks(&self) -> ListTracks<'_> {
        ListTracks::new(&self.db)
    }

    pub fn find_duplicates(&self) -> FindDuplicates<'_> {
        FindDuplicates::new(&self.db)
    }
}

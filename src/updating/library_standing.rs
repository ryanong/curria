//! How up to date the library is: what each step of an update has done so
//! far, and what it would still do.

use anyhow::Result;
use rusqlite::Connection;

use crate::catalog::home::{HomeLocation, HomeRepository, ReadCounts, TrainingPlaylist};
use crate::catalog::{CatalogRepository, LabelRepository};
use crate::embedding::model_files;
use crate::infra::db::Db;
use crate::updating::listen_to_songs::{ListenToSongs, Listener};
use crate::updating::pending_steps::PendingSteps;

/// Dates are the user's local ones, as `YYYY-MM-DD`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LibraryStanding {
    pub home: Option<HomeLocation>,
    pub home_read_on: Option<String>,
    /// What the last read of the home found.
    pub last_read: Option<ReadCounts>,
    /// Playlists that teach a tag, the ones gone from the home included.
    pub training_playlists: Vec<TrainingPlaylist>,
    pub songs: usize,
    /// Missing songs and new ones that share a recording but sound different.
    pub unclear_matches: Vec<crate::song_identity::UnclearPair>,
    /// Songs still to be listened to.
    pub waiting: usize,
    pub listened_on: Option<String>,
    /// Whether every model file listening needs is on this computer.
    pub models_ready: bool,
    pub tagged_songs: usize,
    pub learning_is_due: bool,
    pub learned_on: Option<String>,
    /// Suggested tags the user has not answered.
    pub suggestions: usize,
    pub suggesting_is_due: bool,
    pub suggested_on: Option<String>,
    /// DJ apps whose library is on this computer, to bring music in from.
    pub rekordbox_found: bool,
    pub traktor_found: bool,
    /// A Music library with at least one song, on a Mac.
    pub apple_music_found: bool,
}

impl LibraryStanding {
    /// Whether an update has nothing to do, as far as curria can tell without
    /// reading the home.
    pub fn is_up_to_date(&self) -> bool {
        self.waiting == 0 && !self.learning_is_due && !self.suggesting_is_due
    }
}

pub struct ReviewStanding<'a> {
    db: &'a Db,
}

impl<'a> ReviewStanding<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self) -> Result<LibraryStanding> {
        let conn = self.db.conn();
        let catalog = CatalogRepository::new(conn);
        let labels = LabelRepository::new(conn);
        let homes = HomeRepository::new(conn);
        let pending = PendingSteps::new(self.db);
        let waiting = ListenToSongs::new(self.db).waiting()?;
        Ok(LibraryStanding {
            home: homes.home()?,
            home_read_on: last_date(conn, "SELECT read_at AS at FROM home")?,
            last_read: homes.last_read()?,
            training_playlists: homes.training_playlists()?,
            songs: catalog.audio_sources()?.len(),
            unclear_matches: crate::song_identity::repository::MatchRepository::new(conn)
                .unclear()?
                .into_iter()
                .map(|(missing, new)| crate::song_identity::UnclearPair { missing, new })
                .collect(),
            waiting: waiting.len(),
            listened_on: last_date(
                conn,
                "SELECT created_at AS at FROM muq_track_embeddings
                 UNION ALL SELECT created_at FROM track_embeddings
                 UNION ALL SELECT created_at FROM intensity_curves",
            )?,
            models_ready: model_files::all_present()?,
            tagged_songs: labels.training_set(None)?.len(),
            learning_is_due: pending.learning_is_due()?,
            learned_on: last_date(conn, "SELECT trained_at AS at FROM models")?,
            suggestions: labels.unanswered_suggestions()?,
            suggesting_is_due: pending.suggesting_is_due(&waiting)?,
            suggested_on: last_date(conn, "SELECT scored_at AS at FROM label_scores")?,
            rekordbox_found: is_found(HomeLocation::installed_rekordbox()),
            traktor_found: is_found(HomeLocation::installed_traktor()),
            apple_music_found: HomeLocation::apple_music_found(),
        })
    }
}

fn is_found(location: Result<HomeLocation>) -> bool {
    location.is_ok_and(|location| location.check_exists().is_ok())
}

/// The local date of the latest `at` among `times`.
fn last_date(conn: &Connection, times: &str) -> Result<Option<String>> {
    let sql = format!("SELECT date(MAX(at), 'localtime') FROM ({times})");
    Ok(conn.query_row(&sql, [], |row| row.get(0))?)
}

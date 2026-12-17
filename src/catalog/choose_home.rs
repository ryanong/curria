//! The user chooses the one home library Curria syncs with.

use anyhow::Result;

use crate::catalog::CatalogRepository;
use crate::catalog::home::{HomeLocation, HomeRepository};
use crate::infra::db::Db;

/// What choosing a home changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChooseHomeReport {
    /// A different home was chosen before this one.
    pub replaced: bool,
    /// Training-playlist links dropped because they named the old home's
    /// playlists. Their labels and fits stay.
    pub unlinked_labels: Vec<String>,
}

pub struct ChooseHome<'a> {
    db: &'a Db,
}

impl<'a> ChooseHome<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    pub fn run(&self, location: &HomeLocation) -> Result<ChooseHomeReport> {
        location.check_exists()?;
        let tx = self.db.transaction()?;
        let homes = HomeRepository::new(&tx);
        let replaced = homes.home()?.is_some_and(|current| &current != location);
        let unlinked_labels = if replaced {
            self.forget_old_home(&tx)?
        } else {
            Vec::new()
        };
        homes.set_home(location)?;
        tx.commit()?;
        Ok(ChooseHomeReport {
            replaced,
            unlinked_labels,
        })
    }

    /// Identities and playlist links belong to the old home; the next sync
    /// re-resolves tracks against the new one by path.
    fn forget_old_home(&self, conn: &rusqlite::Connection) -> Result<Vec<String>> {
        let homes = HomeRepository::new(conn);
        CatalogRepository::new(conn).forget_home_identities()?;
        let labels: Vec<String> = homes
            .training_playlists()?
            .into_iter()
            .map(|t| t.label)
            .collect();
        for label in &labels {
            homes.unlink(label)?;
        }
        Ok(labels)
    }
}

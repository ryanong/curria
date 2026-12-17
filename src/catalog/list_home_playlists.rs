//! The home's playlist tree, each node named by its path of names
//! (`Curria/flow`), with the label it trains when it is a training playlist.

use anyhow::{Result, anyhow};
use std::collections::HashMap;

use crate::catalog::home::{
    HomePlaylistId, HomeRepository, HomeSnapshot, PlaylistKind, PlaylistNode,
};
use crate::infra::db::Db;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HomePlaylistEntry {
    pub id: HomePlaylistId,
    /// Names from the top of the tree, joined with `/`.
    pub path: String,
    pub kind: PlaylistKind,
    pub members: usize,
    pub training_label: Option<String>,
}

pub struct ListHomePlaylists<'a> {
    db: &'a Db,
}

impl<'a> ListHomePlaylists<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Every playlist and folder, in path order.
    pub fn run(&self) -> Result<Vec<HomePlaylistEntry>> {
        let homes = HomeRepository::new(self.db.conn());
        let location = homes
            .home()?
            .ok_or_else(|| anyhow!("No home library chosen."))?;
        let labels: HashMap<HomePlaylistId, String> = homes
            .training_playlists()?
            .into_iter()
            .map(|t| (t.playlist, t.label))
            .collect();
        let snapshot = location.open()?.read()?;
        let mut entries: Vec<_> = snapshot
            .playlists
            .iter()
            .map(|node| HomePlaylistEntry {
                id: node.id.clone(),
                path: path_of(&snapshot, node),
                kind: node.kind,
                members: node.members.len(),
                training_label: labels.get(&node.id).cloned(),
            })
            .collect();
        entries.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(entries)
    }

    /// The playlist at `path`, failing when none or several match.
    pub fn find(&self, path: &str) -> Result<HomePlaylistEntry> {
        let mut matches: Vec<_> = self.run()?.into_iter().filter(|e| e.path == path).collect();
        match matches.len() {
            1 => Ok(matches.remove(0)),
            0 => Err(anyhow!(
                "No playlist '{path}' in the home library. 'curria playlists' lists them."
            )),
            n => Err(anyhow!(
                "{n} playlists are named '{path}'; rename one in the home library"
            )),
        }
    }
}

fn path_of(snapshot: &HomeSnapshot, node: &PlaylistNode) -> String {
    let mut names = vec![node.name.clone()];
    let mut parent = node.parent.as_ref();
    while let Some(id) = parent {
        let Some(folder) = snapshot.playlists.iter().find(|p| &p.id == id) else {
            break;
        };
        names.push(folder.name.clone());
        parent = folder.parent.as_ref();
    }
    names.reverse();
    names.join("/")
}

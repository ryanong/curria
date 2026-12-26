//! After a sync, the genre tokens and playlists the user already keeps,
//! offered once each to become tags, journeys or ignored.

use anyhow::{Result, anyhow};
use std::collections::{HashMap, HashSet};

use crate::catalog::genre_tokens;
use crate::catalog::home::{
    HomePlaylistId, HomeRepository, HomeSnapshot, PlaylistKind, PlaylistNode,
};
use crate::catalog::ignored_genres::IgnoredGenres;
use crate::catalog::playlist_guess::{PlaylistFacts, guess};
use crate::catalog::playlist_reviews::{PlaylistChoice, PlaylistReviews};
use crate::catalog::{CatalogRepository, LabelRepository, TrackId};
use crate::infra::db::Db;
use crate::sets::SetRepository;
use crate::sets::set::{Section, Set};

/// A genre token that is neither a tag nor ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingGenre {
    /// As first spelled in the library.
    pub token: String,
    pub songs: Vec<TrackId>,
}

/// A home playlist nobody has reviewed yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingPlaylist {
    pub id: HomePlaylistId,
    pub name: String,
    pub kind: PlaylistKind,
    /// The catalog songs it holds, in playlist order.
    pub songs: Vec<TrackId>,
    pub guess: PlaylistChoice,
}

/// The name of the section a playlist made a journey keeps its songs in.
const JOURNEY_SECTION: &str = "Songs";

pub struct ImportReview<'a> {
    db: &'a Db,
}

impl<'a> ImportReview<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Genre tokens waiting for review, most songs first.
    pub fn pending_genres(&self) -> Result<Vec<PendingGenre>> {
        let conn = self.db.conn();
        let catalog = CatalogRepository::new(conn);
        let labels = LabelRepository::new(conn);
        let ignored = IgnoredGenres::new(conn);
        let tags: HashSet<String> = tag_keys(&labels)?;
        let mut by_key: HashMap<String, PendingGenre> = HashMap::new();
        for track in catalog.tracks()? {
            let genre = track.tags.genre.as_deref().unwrap_or_default();
            for token in genre_tokens::split(genre) {
                let key = genre_tokens::key(&token);
                if tags.contains(&key) || ignored.is_ignored(&token)? {
                    continue;
                }
                let pending = by_key.entry(key).or_insert_with(|| PendingGenre {
                    token,
                    songs: Vec::new(),
                });
                if !pending.songs.contains(&track.id()) {
                    pending.songs.push(track.id());
                }
            }
        }
        let mut pending: Vec<_> = by_key.into_values().collect();
        pending.sort_by(|a, b| {
            b.songs
                .len()
                .cmp(&a.songs.len())
                .then_with(|| genre_tokens::key(&a.token).cmp(&genre_tokens::key(&b.token)))
        });
        Ok(pending)
    }

    /// Make `token` a tag, or join the tag it already names, and confirm it
    /// on every song carrying it. Returns the tag's name.
    pub fn make_genre_tag(&self, token: &str) -> Result<String> {
        let songs = self
            .pending_genres()?
            .into_iter()
            .find(|pending| genre_tokens::same(&pending.token, token))
            .map(|pending| pending.songs)
            .unwrap_or_default();
        self.confirm_tag(token, &songs)
    }

    pub fn ignore_genre(&self, token: &str) -> Result<()> {
        IgnoredGenres::new(self.db.conn()).ignore(token)
    }

    /// Playlists waiting for review, in the home's order. Folders and
    /// playlists already training a tag are not offered; with no home there
    /// are none.
    pub fn pending_playlists(&self) -> Result<Vec<PendingPlaylist>> {
        let conn = self.db.conn();
        let homes = HomeRepository::new(conn);
        if homes.home()?.is_none() {
            return Ok(Vec::new());
        }
        let training: HashSet<HomePlaylistId> = homes
            .training_playlists()?
            .into_iter()
            .map(|linked| linked.playlist)
            .collect();
        let reviews = PlaylistReviews::new(conn);
        let snapshot = self.read_home()?;
        let mut pending = Vec::new();
        for node in &snapshot.playlists {
            if node.kind == PlaylistKind::Folder
                || training.contains(&node.id)
                || reviews.choice(&node.id)?.is_some()
            {
                continue;
            }
            pending.push(self.pending_playlist(&snapshot, node)?);
        }
        Ok(pending)
    }

    /// Apply the user's choice for a playlist and remember it.
    pub fn choose_playlist(&self, playlist: &HomePlaylistId, choice: PlaylistChoice) -> Result<()> {
        let snapshot = self.read_home()?;
        let node = snapshot
            .playlists
            .iter()
            .find(|node| &node.id == playlist)
            .ok_or_else(|| anyhow!("No playlist {} in the home library", playlist.0))?;
        let songs = self.catalog_songs(node)?;
        let tx = self.db.write_transaction()?;
        match choice {
            PlaylistChoice::Tag => {
                self.confirm_tag_in(&tx, &node.name, &songs)?;
            }
            PlaylistChoice::Journey => {
                make_journey(&tx, &node.name, songs)?;
            }
            PlaylistChoice::Ignored => {}
        }
        PlaylistReviews::new(&tx).choose(playlist, choice)?;
        tx.commit()?;
        Ok(())
    }

    fn pending_playlist(
        &self,
        snapshot: &HomeSnapshot,
        node: &PlaylistNode,
    ) -> Result<PendingPlaylist> {
        let songs = self.catalog_songs(node)?;
        let folder = node
            .parent
            .as_ref()
            .and_then(|parent| snapshot.playlists.iter().find(|p| &p.id == parent))
            .map(|parent| parent.name.as_str());
        let guess = guess(&PlaylistFacts {
            smart: node.kind == PlaylistKind::Smart,
            name: &node.name,
            folder,
            songs: songs.len(),
        });
        Ok(PendingPlaylist {
            id: node.id.clone(),
            name: node.name.clone(),
            kind: node.kind,
            songs,
            guess,
        })
    }

    /// The playlist's members the catalog knows, in order.
    fn catalog_songs(&self, node: &PlaylistNode) -> Result<Vec<TrackId>> {
        let catalog = CatalogRepository::new(self.db.conn());
        let mut songs = Vec::new();
        for member in &node.members {
            if let Some(song) = catalog.track_id_for_home_id(&member.0)? {
                songs.push(song);
            }
        }
        Ok(songs)
    }

    fn read_home(&self) -> Result<HomeSnapshot> {
        HomeRepository::new(self.db.conn())
            .home()?
            .ok_or_else(|| anyhow!("No home library chosen."))?
            .open()?
            .read()
    }

    fn confirm_tag(&self, name: &str, songs: &[TrackId]) -> Result<String> {
        let tx = self.db.write_transaction()?;
        let tag = self.confirm_tag_in(&tx, name, songs)?;
        tx.commit()?;
        Ok(tag)
    }

    /// Confirm the tag `name` names on `songs`. A tag whose name matches,
    /// ignoring capitals and surrounding spaces, is joined rather than
    /// doubled. Returns the tag's name.
    fn confirm_tag_in(
        &self,
        conn: &rusqlite::Connection,
        name: &str,
        songs: &[TrackId],
    ) -> Result<String> {
        let labels = LabelRepository::new(conn);
        let tag = existing_tag(&labels, name)?.unwrap_or_else(|| new_tag_name(name));
        for &song in songs {
            labels.hold_membership(song, &tag)?;
        }
        Ok(tag)
    }
}

fn tag_keys(labels: &LabelRepository) -> Result<HashSet<String>> {
    Ok(labels
        .labels_in_creation_order()?
        .iter()
        .map(|tag| genre_tokens::key(tag))
        .collect())
}

fn existing_tag(labels: &LabelRepository, name: &str) -> Result<Option<String>> {
    Ok(labels
        .labels_in_creation_order()?
        .into_iter()
        .find(|tag| genre_tokens::same(tag, name)))
}

/// Tags are named in capitals, as the user types them.
fn new_tag_name(name: &str) -> String {
    name.trim().to_uppercase()
}

fn make_journey(conn: &rusqlite::Connection, name: &str, songs: Vec<TrackId>) -> Result<()> {
    let sets = SetRepository::new(conn);
    let created = sets.create(name)?;
    let section = Section {
        name: JOURNEY_SECTION.into(),
        songs,
    };
    let journey = Set::with_sections(created.id, &created.name, vec![section]);
    sets.replace(&journey)
}

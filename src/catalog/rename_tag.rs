//! Rename a personal tag. Its songs keep their answers under the new name,
//! and their file genres follow.

use anyhow::{Result, bail};

use crate::catalog::CatalogRepository;
use crate::catalog::genre_tokens;
use crate::catalog::genre_write_queue::GenreWriteQueue;
use crate::catalog::tag_names::TagNames;
use crate::infra::db::Db;
use crate::sound_tags::repository::SoundTagRepository;

pub struct RenameTag<'a> {
    db: &'a Db,
}

impl<'a> RenameTag<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Rename `from` to `to`, trimmed. Returns the new name.
    pub fn run(&self, from: &str, to: &str) -> Result<String> {
        let to = to.trim();
        let tx = self.db.write_transaction()?;
        self.refuse(from, to, &tx)?;
        let names = TagNames::new(&tx);
        let songs = names.songs_of(from)?;
        names.rename(from, to)?;
        if !genre_tokens::same(from, to) {
            names.retire(from)?;
        }
        names.unretire(to)?;
        let queue = GenreWriteQueue::new(&tx);
        for song in songs {
            queue.enqueue(song)?;
        }
        tx.commit()?;
        Ok(to.to_string())
    }

    fn refuse(&self, from: &str, to: &str, conn: &rusqlite::Connection) -> Result<()> {
        if to.is_empty() {
            bail!("Type a name first.");
        }
        let tags = CatalogRepository::new(conn).labels_in_creation_order()?;
        if !tags.iter().any(|tag| tag == from) {
            bail!("There is no tag called {from}.");
        }
        let taken = tags
            .iter()
            .find(|tag| *tag != from && genre_tokens::same(tag, to));
        if let Some(tag) = taken {
            bail!("You already have a tag called {tag}.");
        }
        let sound_tags = SoundTagRepository::new(conn).saved()?;
        if let Some(term) = sound_tags.iter().find(|term| genre_tokens::same(term, to)) {
            bail!("The name \"{term}\" is taken by a sound tag.");
        }
        Ok(())
    }
}

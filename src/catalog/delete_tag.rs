//! Delete a personal tag: no song has it any more, and it leaves their file
//! genres.

use anyhow::{Result, bail};

use crate::catalog::genre_write_queue::GenreWriteQueue;
use crate::catalog::tag_names::TagNames;
use crate::infra::db::Db;

pub struct DeleteTag<'a> {
    db: &'a Db,
}

impl<'a> DeleteTag<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Returns how many songs had it.
    pub fn run(&self, tag: &str) -> Result<usize> {
        let tx = self.db.write_transaction()?;
        let names = TagNames::new(&tx);
        let songs = names.songs_of(tag)?;
        if songs.is_empty() {
            bail!("There is no tag called {tag}.");
        }
        names.delete(tag)?;
        names.retire(tag)?;
        let queue = GenreWriteQueue::new(&tx);
        for &song in &songs {
            queue.enqueue(song)?;
        }
        tx.commit()?;
        Ok(songs.len())
    }
}

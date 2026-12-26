//! Bring the genre tag of a song's audio files in step with its tags. Every
//! copy of the song is rewritten, from the tags all its copies hold.

use anyhow::Result;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::catalog::genre_rewrite::rewrite_genre;
use crate::catalog::genre_write_queue::GenreWriteQueue;
use crate::catalog::home::file_genre::{read_file_genre, write_file_genre};
use crate::catalog::ignored_genres::IgnoredGenres;
use crate::catalog::labels::Example;
use crate::catalog::song_key::SongKey;
use crate::catalog::{CatalogRepository, LabelRepository, Track, TrackId};
use crate::infra::db::Db;
use crate::sound_tags::repository::SoundTagRepository;

/// A file whose genre could not be written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailedGenreWrite {
    pub track_id: TrackId,
    pub path: PathBuf,
    pub problem: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GenreWriteReport {
    pub written: usize,
    pub failed: Vec<FailedGenreWrite>,
}

pub struct RewriteGenres<'a> {
    db: &'a Db,
}

impl<'a> RewriteGenres<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Rewrite the songs queued since the last try. Failed ones wait for
    /// [`Self::retry_queued`].
    pub fn run_queued(&self) -> Result<GenreWriteReport> {
        let queued = GenreWriteQueue::new(self.db.conn()).untried()?;
        self.run_and_dequeue(&queued)
    }

    /// Rewrite every queued song, trying failed ones again.
    pub fn retry_queued(&self) -> Result<GenreWriteReport> {
        let queued = GenreWriteQueue::new(self.db.conn()).all()?;
        self.run_and_dequeue(&queued)
    }

    /// How many songs wait to be written, failed ones included.
    pub fn queued(&self) -> Result<usize> {
        Ok(GenreWriteQueue::new(self.db.conn()).all()?.len())
    }

    /// Each copy that failed stays queued, with its problem.
    fn run_and_dequeue(&self, queued: &[TrackId]) -> Result<GenreWriteReport> {
        let report = self.run(queued)?;
        let queue = GenreWriteQueue::new(self.db.conn());
        for &track_id in queued {
            queue.done(track_id)?;
        }
        for failure in &report.failed {
            queue.enqueue(failure.track_id)?;
            queue.failed(failure.track_id, &failure.problem)?;
        }
        Ok(report)
    }

    /// Rewrite the files of every copy of the songs `tracks` belong to.
    pub fn run(&self, tracks: &[TrackId]) -> Result<GenreWriteReport> {
        let catalog = CatalogRepository::new(self.db.conn());
        let every_tag = self.tags_write_back_owns()?;
        let library = catalog.tracks()?;
        let copies = copies_by_song(&library);
        let mut report = GenreWriteReport::default();
        for song in songs_of(tracks, &library) {
            let copies = &copies[&song];
            let song_tags = self.tags_of(copies)?;
            for copy in copies {
                self.rewrite(copy, &every_tag, &song_tags, &mut report)?;
            }
        }
        Ok(report)
    }

    /// Every personal and sound tag name, past ones included so a tag's last
    /// song loses it too, except one the user also ignores as a genre.
    fn tags_write_back_owns(&self) -> Result<Vec<String>> {
        let ignored = IgnoredGenres::new(self.db.conn());
        let mut tags = LabelRepository::new(self.db.conn()).labels_ever_held()?;
        tags.extend(SoundTagRepository::new(self.db.conn()).saved()?);
        let mut owned = Vec::new();
        for tag in tags {
            if !ignored.is_ignored(&tag)? {
                owned.push(tag);
            }
        }
        Ok(owned)
    }

    /// The personal tags any copy holds fully, then its sound tags, in the
    /// order first met.
    fn tags_of(&self, copies: &[&Track]) -> Result<Vec<String>> {
        let mut tags: Vec<String> = Vec::new();
        for copy in copies {
            for tag in self.tags_of_copy(copy.id())? {
                if !tags.contains(&tag) {
                    tags.push(tag);
                }
            }
        }
        Ok(tags)
    }

    fn tags_of_copy(&self, track_id: TrackId) -> Result<Vec<String>> {
        let mut tags: Vec<String> = LabelRepository::new(self.db.conn())
            .labels_for(track_id)?
            .into_iter()
            .filter(|label| label.fit.map(|fit| fit.role()) == Some(Example::Positive))
            .map(|label| label.name)
            .collect();
        tags.extend(SoundTagRepository::new(self.db.conn()).terms_of(track_id)?);
        Ok(tags)
    }

    fn rewrite(
        &self,
        copy: &Track,
        every_tag: &[String],
        song_tags: &[String],
        report: &mut GenreWriteReport,
    ) -> Result<()> {
        let path = Path::new(&copy.source.path);
        let current = read_file_genre(path)
            .or_else(|| copy.tags.genre.clone())
            .unwrap_or_default();
        let wanted = rewrite_genre(&current, every_tag, song_tags);
        if wanted == current {
            return Ok(());
        }
        match write_file_genre(path, &wanted) {
            Ok(()) => {
                CatalogRepository::new(self.db.conn()).set_genre(copy.id(), &wanted)?;
                report.written += 1;
            }
            Err(error) => report.failed.push(FailedGenreWrite {
                track_id: copy.id(),
                path: path.to_path_buf(),
                problem: format!("{error:#}"),
            }),
        }
        Ok(())
    }
}

fn copies_by_song(library: &[Track]) -> HashMap<SongKey, Vec<&Track>> {
    let mut copies: HashMap<SongKey, Vec<&Track>> = HashMap::new();
    for track in library {
        copies.entry(SongKey::of(track)).or_default().push(track);
    }
    copies
}

fn songs_of(tracks: &[TrackId], library: &[Track]) -> HashSet<SongKey> {
    let wanted: BTreeSet<TrackId> = tracks.iter().copied().collect();
    library
        .iter()
        .filter(|track| wanted.contains(&track.id()))
        .map(SongKey::of)
        .collect()
}

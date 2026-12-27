//! The user adds a song to a set or a tag, and may take that back.

use anyhow::Result;

use crate::catalog::label_track::LabelTrack;
use crate::catalog::{Fit, LabelRepository, TrackId};
use crate::infra::db::Db;
use crate::sets::{Set, SetId, SetRepository};
use crate::sound_tags::membership::SoundTags;

/// Where a song can be added.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SongTarget {
    Set(SetId),
    PersonalTag(String),
    SoundTag(String),
}

/// A song that was added, with what it takes to put things back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedSong {
    pub song: TrackId,
    pub to: AddedTo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AddedTo {
    /// The set as the add left it.
    Set(Set),
    /// The rating that said Yes, by its place in the label history.
    PersonalTag { tag: String, rating: i64 },
    /// How the song was switched before, or `None` when it followed its
    /// likeness.
    SoundTag {
        term: String,
        switch_before: Option<bool>,
    },
}

impl AddedSong {
    pub fn target(&self) -> SongTarget {
        match &self.to {
            AddedTo::Set(as_left) => SongTarget::Set(as_left.id),
            AddedTo::PersonalTag { tag, .. } => SongTarget::PersonalTag(tag.clone()),
            AddedTo::SoundTag { term, .. } => SongTarget::SoundTag(term.clone()),
        }
    }
}

pub struct AddSong<'a> {
    db: &'a Db,
}

impl<'a> AddSong<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self { db }
    }

    /// Put `song` at the end of a set, answer Yes to a personal tag, or
    /// switch a sound tag on. `None`, changing nothing, when it is already
    /// fully there.
    pub fn run(&self, song: TrackId, target: &SongTarget) -> Result<Option<AddedSong>> {
        let to = match target {
            SongTarget::Set(set) => self.to_set(song, *set)?,
            SongTarget::PersonalTag(tag) => self.to_personal_tag(song, tag)?,
            SongTarget::SoundTag(term) => self.to_sound_tag(song, term)?,
        };
        Ok(to.map(|to| AddedSong { song, to }))
    }

    /// Put things back as they were before the song was added. Returns
    /// whether it did: a song changed there since is left alone.
    pub fn undo(&self, added: &AddedSong) -> Result<bool> {
        match &added.to {
            AddedTo::Set(as_left) => self.take_out_of_set(added.song, as_left),
            AddedTo::PersonalTag { tag, rating } => self.withdraw(added.song, tag, *rating),
            AddedTo::SoundTag {
                term,
                switch_before,
            } => {
                let change = SoundTags::new(self.db).take_back(term, added.song, *switch_before)?;
                Ok(change.is_some())
            }
        }
    }

    fn to_set(&self, song: TrackId, set: SetId) -> Result<Option<AddedTo>> {
        let tx = self.db.write_transaction()?;
        let sets = SetRepository::new(&tx);
        let mut stored = sets.open(set)?;
        if !stored.add_at_end(song) {
            return Ok(None);
        }
        sets.replace(&stored)?;
        tx.commit()?;
        Ok(Some(AddedTo::Set(stored)))
    }

    fn take_out_of_set(&self, song: TrackId, as_left: &Set) -> Result<bool> {
        let tx = self.db.write_transaction()?;
        let sets = SetRepository::new(&tx);
        if !sets.is_stored(as_left.id)? {
            return Ok(false);
        }
        let mut stored = sets.open(as_left.id)?;
        if !stored.remove_unless_moved(song, as_left) {
            return Ok(false);
        }
        sets.replace(&stored)?;
        tx.commit()?;
        Ok(true)
    }

    fn to_personal_tag(&self, song: TrackId, tag: &str) -> Result<Option<AddedTo>> {
        let labels = LabelRepository::new(self.db.conn());
        let has_it = labels
            .labels_for(song)?
            .iter()
            .any(|label| label.name == tag && label.is_positive());
        if has_it {
            return Ok(None);
        }
        LabelTrack::new(self.db).label(song, tag, Fit::ASSIGNED)?;
        let rating = labels
            .latest_rating(song, tag)?
            .expect("a rating was just recorded");
        Ok(Some(AddedTo::PersonalTag {
            tag: tag.to_string(),
            rating,
        }))
    }

    fn withdraw(&self, song: TrackId, tag: &str, rating: i64) -> Result<bool> {
        let labels = LabelRepository::new(self.db.conn());
        if labels.latest_rating(song, tag)? != Some(rating) {
            return Ok(false);
        }
        labels.undo_rating(song, tag)?;
        Ok(true)
    }

    fn to_sound_tag(&self, song: TrackId, term: &str) -> Result<Option<AddedTo>> {
        let given = SoundTags::new(self.db).give(term, song)?;
        Ok(given.map(|given| AddedTo::SoundTag {
            term: given.change.term,
            switch_before: given.switch_before,
        }))
    }
}

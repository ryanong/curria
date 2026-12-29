//! Find a sound in the vocabulary, see its songs, and save it as a sound tag.

use std::collections::{BTreeSet, HashMap, HashSet};

use anyhow::{Result, anyhow, bail};

use crate::catalog::genre_write_queue::GenreWriteQueue;
use crate::catalog::song_key::SongKey;
use crate::catalog::tag_names::TagNames;
use crate::catalog::{CatalogRepository, LabelRepository, TrackId};
use crate::embedding::repository::EmbeddingRepository;
use crate::infra::db::Db;
use crate::search::ranking::whole_track_similarities;
use crate::sound_tags::repository::SoundTagRepository;
use crate::sound_tags::vocabulary::{Term, Vocabulary};

/// A vocabulary term with how many shown songs have it.
#[derive(Debug, Clone, PartialEq)]
pub struct TermSummary {
    pub term: Term,
    pub songs: usize,
    pub saved: bool,
}

/// One song's likeness to a term, and whether it has the sound.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundSong {
    pub track_id: TrackId,
    pub likeness: f32,
    pub has_sound: bool,
    /// Whether it is alike enough to have the sound unless switched off.
    pub alike_enough: bool,
    /// Whether the user switched it on or off by hand.
    pub switched: bool,
}

impl SoundSong {
    /// Switched by hand before curria has heard the song.
    fn unheard(track_id: TrackId, is_on: bool) -> Self {
        Self {
            track_id,
            likeness: 0.0,
            has_sound: is_on,
            alike_enough: false,
            switched: true,
        }
    }
}

/// A saved sound tag beside one song: how alike they are, and whether the
/// song has it.
#[derive(Debug, Clone, PartialEq)]
pub struct SongSound {
    pub term: String,
    pub likeness: f32,
    pub has_sound: bool,
}

/// Songs that joined or left a sound tag since its members were last recorded.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MembershipChange {
    pub term: String,
    pub joined: BTreeSet<TrackId>,
    pub left: BTreeSet<TrackId>,
}

impl MembershipChange {
    pub fn is_empty(&self) -> bool {
        self.joined.is_empty() && self.left.is_empty()
    }
}

/// A sound tag switched on for a song that lacked it.
#[derive(Debug, Clone, PartialEq)]
pub struct GivenSound {
    pub change: MembershipChange,
    /// How the song was switched before, or `None` when it followed its
    /// likeness.
    pub switch_before: Option<bool>,
}

pub struct SoundTags<'a> {
    db: &'a Db,
    vocabulary: Vocabulary,
}

impl<'a> SoundTags<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self::with_vocabulary(db, Vocabulary::shipped())
    }

    pub fn with_vocabulary(db: &'a Db, vocabulary: Vocabulary) -> Self {
        Self { db, vocabulary }
    }

    /// Encode every vocabulary term not yet cached. Loading the text encoder
    /// takes seconds, so this runs once and counts are then read from memory.
    pub fn cache_term_embeddings(&self, encode: &dyn Fn(&str) -> Result<Vec<f32>>) -> Result<()> {
        let repository = self.repository();
        for term in self.vocabulary.terms() {
            if repository.term_embedding(&term.text)?.is_none() {
                repository.store_term_embedding(&term.text, &encode(&term.text)?)?;
            }
        }
        Ok(())
    }

    /// Whether every vocabulary term has a cached embedding.
    pub fn needs_term_embeddings(&self) -> Result<bool> {
        let repository = self.repository();
        for term in self.vocabulary.terms() {
            if repository.term_embedding(&term.text)?.is_none() {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Vocabulary terms containing `filter`, ignoring case, in vocabulary
    /// order, each with its song count. An empty filter lists every term.
    pub fn terms(&self, filter: &str) -> Result<Vec<TermSummary>> {
        let filter = filter.trim().to_lowercase();
        let means = self.library_means()?;
        let shown = self.shown_songs()?;
        let saved: HashSet<String> = self.repository().saved()?.into_iter().collect();
        self.vocabulary
            .terms()
            .iter()
            .filter(|term| term.text.to_lowercase().contains(&filter))
            .map(|term| {
                let mut songs = self.songs_from(term, &means)?;
                songs.retain(|song| shown.contains(&song.track_id));
                Ok(TermSummary {
                    term: term.clone(),
                    songs: songs.iter().filter(|song| song.has_sound).count(),
                    saved: saved.contains(&term.text),
                })
            })
            .collect()
    }

    /// The terms saved as sound tags, oldest first.
    pub fn saved(&self) -> Result<Vec<String>> {
        self.repository().saved()
    }

    /// The saved sound tag named `name`, ignoring case.
    pub fn saved_named(&self, name: &str) -> Result<Option<String>> {
        Ok(self
            .saved()?
            .into_iter()
            .find(|term| term.eq_ignore_ascii_case(name)))
    }

    /// Shown songs that have `term` or were switched for it, most alike first.
    pub fn songs(&self, term: &str) -> Result<Vec<SoundSong>> {
        let shown = self.shown_songs()?;
        let mut songs = self.songs_hidden_too(term)?;
        songs.retain(|song| shown.contains(&song.track_id));
        Ok(songs)
    }

    fn songs_hidden_too(&self, term: &str) -> Result<Vec<SoundSong>> {
        let term = self.term(term)?;
        self.songs_from(term, &self.library_means()?)
    }

    /// Up to `limit` different shown songs that are not quite alike enough to have
    /// `term`, most alike first. Copies of one song are listed once, and not
    /// at all when the user has switched any of them for it.
    pub fn near_misses(&self, term: &str, limit: usize) -> Result<Vec<SoundSong>> {
        let term = self.term(term)?;
        let song_keys = CatalogRepository::new(self.db.conn()).song_keys()?;
        let mut spoken_for: HashSet<SongKey> = self
            .repository()
            .switches(&term.text)?
            .keys()
            .filter_map(|track_id| song_keys.get(track_id).cloned())
            .collect();
        let mut songs = self.heard_songs(term, &self.library_means()?)?;
        let shown = self.shown_songs()?;
        songs.retain(|song| !song.alike_enough && shown.contains(&song.track_id));
        sort_most_alike_first(&mut songs);
        songs.retain(|song| {
            song_keys
                .get(&song.track_id)
                .is_some_and(|key| spoken_for.insert(key.clone()))
        });
        songs.truncate(limit);
        Ok(songs)
    }

    /// Every saved sound tag with the song's likeness to it, most alike
    /// first. A song not heard yet has only those switched by hand for it.
    pub fn of_song(&self, track_id: TrackId) -> Result<Vec<SongSound>> {
        let Some(song) = EmbeddingRepository::new(self.db.conn()).mean_embedding(track_id)? else {
            return self.switched_for_unheard(track_id);
        };
        let mut sounds = self
            .saved()?
            .iter()
            .map(|text| self.song_sound(self.term(text)?, track_id, &song))
            .collect::<Result<Vec<_>>>()?;
        sounds.sort_by(|a, b| b.likeness.total_cmp(&a.likeness));
        Ok(sounds)
    }

    fn switched_for_unheard(&self, track_id: TrackId) -> Result<Vec<SongSound>> {
        let mut sounds = Vec::new();
        for term in self.saved()? {
            if let Some(has_sound) = self.switch_of(&term, track_id)? {
                sounds.push(SongSound {
                    term,
                    likeness: 0.0,
                    has_sound,
                });
            }
        }
        Ok(sounds)
    }

    fn song_sound(&self, term: &Term, track_id: TrackId, song: &[f32]) -> Result<SongSound> {
        let embedding = self.term_embedding(&term.text)?;
        let likeness = whole_track_similarities(&embedding, &[(track_id, song.to_vec())])[0].score;
        let switch = self
            .repository()
            .switches(&term.text)?
            .get(&track_id)
            .copied();
        Ok(SongSound {
            term: term.text.clone(),
            likeness,
            has_sound: switch.unwrap_or(likeness >= term.threshold),
        })
    }

    /// The songs that have `term`, hidden ones too: hiding a song does not
    /// take its sound tags out of its file's genre.
    pub fn members(&self, term: &str) -> Result<BTreeSet<TrackId>> {
        Ok(self
            .songs_hidden_too(term)?
            .into_iter()
            .filter(|song| song.has_sound)
            .map(|song| song.track_id)
            .collect())
    }

    /// Save `term` as a sound tag. Its songs have it at once.
    pub fn save(&self, term: &str) -> Result<MembershipChange> {
        let term = self.term(term)?.text.clone();
        self.reject_personal_tag_named(&term)?;
        let tx = self.db.transaction()?;
        SoundTagRepository::new(&tx).save(&term)?;
        let change = self.record_members(&SoundTagRepository::new(&tx), &term)?;
        tx.commit()?;
        Ok(change)
    }

    /// Remove a saved sound tag, and from its songs' file genres. Returns
    /// the songs that had it.
    pub fn remove(&self, term: &str) -> Result<MembershipChange> {
        let term = self.saved_term(term)?;
        let tx = self.db.transaction()?;
        let repository = SoundTagRepository::new(&tx);
        let change = MembershipChange {
            joined: BTreeSet::new(),
            left: repository.members(&term)?,
            term,
        };
        repository.remove(&change.term)?;
        TagNames::new(&tx).retire(&change.term)?;
        queue_genre_writes(&tx, &change)?;
        tx.commit()?;
        Ok(change)
    }

    /// Switch a saved sound tag on or off for one song, for good.
    pub fn switch(&self, term: &str, track_id: TrackId, is_on: bool) -> Result<MembershipChange> {
        let term = self.saved_term(term)?;
        let tx = self.db.transaction()?;
        SoundTagRepository::new(&tx).switch(&term, track_id, is_on)?;
        let change = self.record_members(&SoundTagRepository::new(&tx), &term)?;
        tx.commit()?;
        Ok(change)
    }

    /// Forget how a song was switched for a saved sound tag, so it has the
    /// sound by its likeness again.
    pub fn clear_switch(&self, term: &str, track_id: TrackId) -> Result<MembershipChange> {
        let term = self.saved_term(term)?;
        let tx = self.db.transaction()?;
        let repository = SoundTagRepository::new(&tx);
        repository.remove_switch(&term, track_id)?;
        let change = self.record_members(&repository, &term)?;
        tx.commit()?;
        Ok(change)
    }

    /// Switch a saved sound tag on for a song. `None`, changing nothing, when
    /// the song has the sound already.
    pub fn give(&self, term: &str, track_id: TrackId) -> Result<Option<GivenSound>> {
        let term = self.saved_term(term)?;
        if self.members(&term)?.contains(&track_id) {
            return Ok(None);
        }
        let switch_before = self.switch_of(&term, track_id)?;
        let change = self.switch(&term, track_id, true)?;
        Ok(Some(GivenSound {
            change,
            switch_before,
        }))
    }

    /// Put a song's switch back as it was before [`Self::give`]. `None`,
    /// changing nothing, when the song is no longer switched on.
    pub fn take_back(
        &self,
        term: &str,
        track_id: TrackId,
        switch_before: Option<bool>,
    ) -> Result<Option<MembershipChange>> {
        let Some(term) = self.saved_named(term)? else {
            return Ok(None);
        };
        if self.switch_of(&term, track_id)? != Some(true) {
            return Ok(None);
        }
        let tx = self.db.write_transaction()?;
        let repository = SoundTagRepository::new(&tx);
        match switch_before {
            Some(is_on) => repository.switch(&term, track_id, is_on)?,
            None => repository.remove_switch(&term, track_id)?,
        }
        let change = self.record_members(&repository, &term)?;
        tx.commit()?;
        Ok(Some(change))
    }

    fn switch_of(&self, term: &str, track_id: TrackId) -> Result<Option<bool>> {
        Ok(self.repository().switches(term)?.get(&track_id).copied())
    }

    /// Bring every saved sound tag's recorded members up to date, after new
    /// songs are heard or thresholds change, and say what moved.
    pub fn refresh(&self) -> Result<Vec<MembershipChange>> {
        let tx = self.db.transaction()?;
        let repository = SoundTagRepository::new(&tx);
        let changes = repository
            .saved()?
            .iter()
            .map(|term| self.record_members(&repository, term))
            .collect::<Result<Vec<_>>>()?;
        tx.commit()?;
        Ok(changes.into_iter().filter(|c| !c.is_empty()).collect())
    }

    fn record_members(
        &self,
        repository: &SoundTagRepository,
        term: &str,
    ) -> Result<MembershipChange> {
        let before = repository.members(term)?;
        let after = self.members(term)?;
        repository.replace_members(term, &after)?;
        let change = MembershipChange {
            term: term.to_string(),
            joined: after.difference(&before).copied().collect(),
            left: before.difference(&after).copied().collect(),
        };
        queue_genre_writes(repository.conn(), &change)?;
        Ok(change)
    }

    fn songs_from(&self, term: &Term, means: &[(TrackId, Vec<f32>)]) -> Result<Vec<SoundSong>> {
        let mut songs = self.heard_songs(term, means)?;
        songs.retain(|song| song.has_sound || song.switched);
        let switches = self.repository().switches(&term.text)?;
        songs.extend(self.switched_unheard(&switches, means)?);
        sort_most_alike_first(&mut songs);
        Ok(songs)
    }

    /// Every song curria has heard, beside `term`.
    fn heard_songs(&self, term: &Term, means: &[(TrackId, Vec<f32>)]) -> Result<Vec<SoundSong>> {
        let embedding = self.term_embedding(&term.text)?;
        let switches = self.repository().switches(&term.text)?;
        Ok(whole_track_similarities(&embedding, means)
            .into_iter()
            .map(|similarity| {
                let switch = switches.get(&similarity.track_id).copied();
                let alike_enough = similarity.score >= term.threshold;
                SoundSong {
                    track_id: similarity.track_id,
                    likeness: similarity.score,
                    has_sound: switch.unwrap_or(alike_enough),
                    alike_enough,
                    switched: switch.is_some(),
                }
            })
            .collect())
    }

    /// Songs switched on or off before curria has heard them, so with no
    /// likeness.
    fn switched_unheard(
        &self,
        switches: &HashMap<TrackId, bool>,
        means: &[(TrackId, Vec<f32>)],
    ) -> Result<Vec<SoundSong>> {
        let heard: HashSet<TrackId> = means.iter().map(|(track_id, _)| *track_id).collect();
        let mut unheard = switches.clone();
        unheard.retain(|track_id, _| !heard.contains(track_id));
        if unheard.is_empty() {
            return Ok(Vec::new());
        }
        let present = self.songs_in_library()?;
        unheard.retain(|track_id, _| present.contains(track_id));
        Ok(unheard
            .into_iter()
            .map(|(track_id, is_on)| SoundSong::unheard(track_id, is_on))
            .collect())
    }

    fn songs_in_library(&self) -> Result<HashSet<TrackId>> {
        Ok(CatalogRepository::new(self.db.conn())
            .tracks()?
            .iter()
            .map(|track| track.id())
            .collect())
    }

    fn shown_songs(&self) -> Result<HashSet<TrackId>> {
        CatalogRepository::new(self.db.conn()).shown_ids()
    }

    /// Mean embeddings of the songs in the library.
    fn library_means(&self) -> Result<Vec<(TrackId, Vec<f32>)>> {
        let present = self.songs_in_library()?;
        Ok(EmbeddingRepository::new(self.db.conn())
            .all_mean_embeddings()?
            .into_iter()
            .filter(|(track_id, _)| present.contains(track_id))
            .collect())
    }

    fn term_embedding(&self, term: &str) -> Result<Vec<f32>> {
        self.repository()
            .term_embedding(term)?
            .ok_or_else(|| anyhow!("The sound \"{term}\" has not been prepared yet"))
    }

    fn term(&self, text: &str) -> Result<&Term> {
        self.vocabulary
            .term(text)
            .ok_or_else(|| anyhow!("\"{text}\" is not a sound curria knows"))
    }

    fn saved_term(&self, name: &str) -> Result<String> {
        self.saved_named(name)?
            .ok_or_else(|| anyhow!("\"{name}\" is not a saved sound tag"))
    }

    fn reject_personal_tag_named(&self, term: &str) -> Result<()> {
        let personal = LabelRepository::new(self.db.conn()).labels_in_creation_order()?;
        if let Some(name) = personal.iter().find(|name| name.eq_ignore_ascii_case(term)) {
            bail!("The name \"{name}\" is taken by a personal tag");
        }
        Ok(())
    }

    fn repository(&self) -> SoundTagRepository<'_> {
        SoundTagRepository::new(self.db.conn())
    }
}

fn sort_most_alike_first(songs: &mut [SoundSong]) {
    songs.sort_by(|a, b| {
        b.likeness
            .total_cmp(&a.likeness)
            .then(a.track_id.cmp(&b.track_id))
    });
}

/// Songs that joined or left a sound tag need their file genre rewritten.
fn queue_genre_writes(conn: &rusqlite::Connection, change: &MembershipChange) -> Result<()> {
    let queue = GenreWriteQueue::new(conn);
    for &track_id in change.joined.iter().chain(&change.left) {
        queue.enqueue(track_id)?;
    }
    Ok(())
}

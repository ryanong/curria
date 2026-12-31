//! Finding the songs that sound like a phrase, before anything is tagged:
//! every song from most to least alike, with a line to start from.

use std::collections::{HashMap, HashSet};

use anyhow::{Result, anyhow};

use crate::catalog::{CatalogRepository, TrackId, genre_tokens};
use crate::embedding::text_encoder::UnreadableWords;
use crate::infra::db::Db;
use crate::search::ranking::whole_track_similarities;
use crate::sound_tags::heard_songs::{self, HeardSong};
use crate::sound_tags::repository::SoundTagRepository;
use crate::sound_tags::usable_name::{UnusableName, why_unusable};
use crate::sound_tags::vocabulary::{Term, Vocabulary};

/// The line starts among the closest one in this many songs. Over more, the
/// slow fall of the whole library hides the first steep one.
const SONGS_PER_CLOSEST: usize = 10;

/// Songs less alike than this stop matching, so the line starts above them.
/// The user can still move it below.
const LEAST_ALIKE_AT_START: f32 = 0.2;

/// Songs named beside a suggestion.
const CLOSEST_NAMED: usize = 3;

/// A song beside a phrase.
#[derive(Debug, Clone, PartialEq)]
pub struct AlikeSong {
    pub track_id: TrackId,
    pub likeness: f32,
    /// How the user switched the sound for this song, if they did.
    pub switch: Option<bool>,
}

/// Every shown song curria has heard beside a phrase, most alike first.
#[derive(Debug, Clone, PartialEq)]
pub struct SoundSongs {
    pub phrase: String,
    /// The likeness at which the line starts.
    pub threshold: f32,
    pub songs: Vec<AlikeSong>,
    /// Shown songs switched on before curria has heard them.
    pub unheard_with_sound: usize,
}

/// What came of describing a sound.
#[derive(Debug, Clone, PartialEq)]
pub enum FoundSound {
    Songs(SoundSongs),
    /// It is a sound tag already, by this name.
    Saved(String),
    Unusable(UnusableName),
    /// The listening model knows none of the words.
    UnreadableWords,
    /// Curria has not listened to any song yet.
    NoneHeard,
}

/// A suggested sound with the songs closest to it, each song once.
#[derive(Debug, Clone, PartialEq)]
pub struct SuggestedSound {
    pub text: String,
    pub closest: Vec<TrackId>,
}

/// The suggestions not saved yet, and how many songs they were compared with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SuggestedSounds {
    pub songs_heard: usize,
    pub sounds: Vec<SuggestedSound>,
}

pub struct FindSound<'a> {
    db: &'a Db,
    vocabulary: Vocabulary,
}

impl<'a> FindSound<'a> {
    pub fn new(db: &'a Db) -> Self {
        Self::with_vocabulary(db, Vocabulary::shipped())
    }

    pub fn with_vocabulary(db: &'a Db, vocabulary: Vocabulary) -> Self {
        Self { db, vocabulary }
    }

    /// The songs that sound like `phrase`. Stores nothing.
    pub fn run(
        &self,
        phrase: &str,
        encode: &dyn Fn(&str) -> Result<Vec<f32>>,
    ) -> Result<FoundSound> {
        let phrase = phrase.trim();
        if let Some(saved) = self.saved_as(phrase)? {
            return Ok(FoundSound::Saved(saved));
        }
        if let Some(reason) = why_unusable(self.db.conn(), phrase)? {
            return Ok(FoundSound::Unusable(reason));
        }
        let heard = heard_songs::shown(self.db)?;
        if heard.is_empty() {
            return Ok(FoundSound::NoneHeard);
        }
        let embedding = match encode(phrase) {
            Ok(embedding) => embedding,
            Err(error) if error.is::<UnreadableWords>() => return Ok(FoundSound::UnreadableWords),
            Err(error) => return Err(error),
        };
        let songs = self.beside(phrase, &embedding, &heard)?;
        let threshold = match self.vocabulary.term(phrase) {
            Some(suggestion) => suggestion.threshold,
            None => starting_threshold(&songs),
        };
        Ok(FoundSound::Songs(
            self.sound_songs(phrase, threshold, songs)?,
        ))
    }

    /// The songs beside a saved sound tag, for moving its line.
    pub fn of_saved(&self, term: &str) -> Result<SoundSongs> {
        let repository = self.repository();
        let threshold = repository
            .threshold(term)?
            .ok_or_else(|| anyhow!("\"{term}\" is not a saved sound tag"))?;
        let embedding = self.stored_embedding(term)?;
        let songs = self.beside(term, &embedding, &heard_songs::shown(self.db)?)?;
        self.sound_songs(term, threshold, songs)
    }

    /// The suggestions with no stored embedding, which [`Self::suggestions`]
    /// needs. None when there is no song to compare them with.
    pub fn unprepared_suggestions(&self) -> Result<Vec<String>> {
        if heard_songs::shown(self.db)?.is_empty() {
            return Ok(Vec::new());
        }
        let mut unprepared = Vec::new();
        for suggestion in self.unsaved_suggestions()? {
            if self
                .repository()
                .term_embedding(&suggestion.text)?
                .is_none()
            {
                unprepared.push(suggestion.text.clone());
            }
        }
        Ok(unprepared)
    }

    /// The suggestions the user has not saved, in the order shipped.
    pub fn suggestions(&self) -> Result<SuggestedSounds> {
        let heard = heard_songs::shown(self.db)?;
        let sounds = self
            .unsaved_suggestions()?
            .into_iter()
            .map(|suggestion| {
                Ok(SuggestedSound {
                    text: suggestion.text.clone(),
                    closest: self.closest_to(suggestion, &heard)?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(SuggestedSounds {
            songs_heard: heard.len(),
            sounds,
        })
    }

    fn unsaved_suggestions(&self) -> Result<Vec<&Term>> {
        let saved = self.repository().saved()?;
        Ok(self
            .vocabulary
            .terms()
            .iter()
            .filter(|term| {
                !saved
                    .iter()
                    .any(|name| genre_tokens::same(name, &term.text))
            })
            .collect())
    }

    fn closest_to(&self, suggestion: &Term, heard: &[HeardSong]) -> Result<Vec<TrackId>> {
        if heard.is_empty() {
            return Ok(Vec::new());
        }
        let embedding = self.stored_embedding(&suggestion.text)?;
        let song_keys = CatalogRepository::new(self.db.conn()).song_keys()?;
        let mut named = HashSet::new();
        Ok(self
            .beside(&suggestion.text, &embedding, heard)?
            .into_iter()
            .map(|song| song.track_id)
            .filter(|track_id| named.insert(song_keys.get(track_id)))
            .take(CLOSEST_NAMED)
            .collect())
    }

    /// `heard` beside the phrase, most alike first.
    fn beside(
        &self,
        phrase: &str,
        embedding: &[f32],
        heard: &[HeardSong],
    ) -> Result<Vec<AlikeSong>> {
        let switches = self.repository().switches(phrase)?;
        let mut songs: Vec<AlikeSong> = whole_track_similarities(embedding, heard)
            .into_iter()
            .map(|similarity| AlikeSong {
                track_id: similarity.track_id,
                likeness: similarity.score,
                switch: switches.get(&similarity.track_id).copied(),
            })
            .collect();
        songs.sort_by(|a, b| {
            b.likeness
                .total_cmp(&a.likeness)
                .then(a.track_id.cmp(&b.track_id))
        });
        Ok(songs)
    }

    fn sound_songs(
        &self,
        phrase: &str,
        threshold: f32,
        songs: Vec<AlikeSong>,
    ) -> Result<SoundSongs> {
        Ok(SoundSongs {
            phrase: phrase.to_string(),
            threshold,
            unheard_with_sound: self.unheard_with_sound(phrase, &songs)?,
            songs,
        })
    }

    fn unheard_with_sound(&self, phrase: &str, heard: &[AlikeSong]) -> Result<usize> {
        let mut switches: HashMap<TrackId, bool> = self.repository().switches(phrase)?;
        for song in heard {
            switches.remove(&song.track_id);
        }
        let shown = CatalogRepository::new(self.db.conn()).shown_ids()?;
        Ok(switches
            .iter()
            .filter(|(track_id, is_on)| **is_on && shown.contains(track_id))
            .count())
    }

    fn saved_as(&self, phrase: &str) -> Result<Option<String>> {
        let saved = self.repository().saved()?;
        Ok(saved
            .into_iter()
            .find(|term| genre_tokens::same(term, phrase)))
    }

    fn stored_embedding(&self, term: &str) -> Result<Vec<f32>> {
        self.repository()
            .term_embedding(term)?
            .ok_or_else(|| anyhow!("The sound \"{term}\" has not been prepared yet"))
    }

    fn repository(&self) -> SoundTagRepository<'_> {
        SoundTagRepository::new(self.db.conn())
    }
}

fn starting_threshold(songs: &[AlikeSong]) -> f32 {
    let likenesses: Vec<f32> = songs.iter().map(|song| song.likeness).collect();
    likenesses[songs_above_first_line(&likenesses) - 1]
}

/// How many songs are above the line for a phrase the user typed, at least
/// one. `likenesses` has at least one, highest first.
pub fn songs_above_first_line(likenesses: &[f32]) -> usize {
    let alike_enough = likenesses.partition_point(|&likeness| likeness >= LEAST_ALIKE_AT_START);
    songs_before_levelling_off(likenesses)
        .min(alike_enough)
        .max(1)
}

/// How many songs come before their likeness levels off, at least one. That is
/// the sharpest bend among the closest 10%: where likeness is furthest below a
/// straight line from the first of them to the last.
fn songs_before_levelling_off(likenesses: &[f32]) -> usize {
    let closest = &likenesses[..(likenesses.len() / SONGS_PER_CLOSEST).max(1)];
    let (first, last) = (closest[0], closest[closest.len() - 1]);
    let below_straight = |nth: usize| {
        let along = nth as f32 / closest.len() as f32;
        first + (last - first) * along - closest[nth]
    };
    (0..closest.len())
        .max_by(|&a, &b| below_straight(a).total_cmp(&below_straight(b)))
        .map_or(1, |bend| bend.max(1))
}

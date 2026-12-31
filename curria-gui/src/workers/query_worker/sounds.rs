//! Finding songs by a phrase, and keeping it as a sound tag.

use std::cell::RefCell;

use anyhow::Result;
use curria::{FoundSound, SoundTagCount, SuggestedSounds};

use super::{Answerer, SoundChange, loaded};

/// The phrase tried last, encoded. It is stored once it is saved.
pub(super) struct TriedPhrase {
    phrase: String,
    embedding: Vec<f32>,
}

impl Answerer {
    /// Saved sound tags are encoded again after the listening model changed.
    pub(super) fn count_sound_tags(&mut self) -> Result<Vec<SoundTagCount>> {
        let unprepared = self.library.sound_tags().unprepared()?;
        self.prepare_sounds(&unprepared)?;
        self.library.sound_tags().counts()
    }

    /// Suggestions are encoded once, the first time they are shown.
    pub(super) fn suggest_sounds(&mut self) -> Result<SuggestedSounds> {
        let unprepared = self.library.find_sound().unprepared_suggestions()?;
        self.prepare_sounds(&unprepared)?;
        self.library.find_sound().suggestions()
    }

    fn prepare_sounds(&mut self, sounds: &[String]) -> Result<()> {
        if sounds.is_empty() {
            return Ok(());
        }
        let encode = loaded(&mut self.text_encoder, &self.load_text_encoder)?;
        self.library.sound_tags().prepare(sounds, encode)
    }

    /// The text encoder is loaded only for a phrase that needs it.
    pub(super) fn find_sound(&mut self, phrase: &str) -> Result<FoundSound> {
        let text_encoder = RefCell::new(&mut self.text_encoder);
        let tried = RefCell::new(None);
        let encode = |phrase: &str| {
            let mut text_encoder = text_encoder.borrow_mut();
            let embedding = loaded(&mut text_encoder, &self.load_text_encoder)?(phrase)?;
            tried.replace(Some(TriedPhrase {
                phrase: phrase.to_string(),
                embedding: embedding.clone(),
            }));
            Ok(embedding)
        };
        let found = self.library.find_sound().run(phrase, &encode)?;
        self.tried_phrase = tried.into_inner();
        Ok(found)
    }

    pub(super) fn change_sound(&mut self, change: SoundChange) -> Result<()> {
        let library = &self.library;
        match change {
            SoundChange::Save { phrase, threshold } => {
                let embedding = self.embedding_of(&phrase)?;
                self.library
                    .sound_tags()
                    .save(&phrase, threshold, &embedding)
            }
            SoundChange::MoveLine { term, threshold } => {
                library.sound_tags().move_line(&term, threshold)
            }
            SoundChange::Remove { term } => library.sound_tags().remove(&term),
            SoundChange::Switch { term, track, is_on } => {
                library.sound_tags().switch(&term, track, is_on)
            }
            SoundChange::ClearSwitch { term, track } => {
                library.sound_tags().clear_switch(&term, track)
            }
        }
        .map(drop)
    }

    fn embedding_of(&mut self, phrase: &str) -> Result<Vec<f32>> {
        match &self.tried_phrase {
            Some(tried) if tried.phrase == phrase => Ok(tried.embedding.clone()),
            _ => loaded(&mut self.text_encoder, &self.load_text_encoder)?(phrase),
        }
    }
}

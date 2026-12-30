//! The text half of the listening model: a text to a vector comparable with
//! the matching embeddings of songs.

use anyhow::{Context, Result, anyhow};
use ort::session::Session;
use ort::value::Tensor;
use std::cell::RefCell;
use thiserror::Error;
use tokenizers::Tokenizer;

use crate::embedding::MATCHING_DIM;
use crate::embedding::audio_encoder::read_vector;
use crate::embedding::model_files;
use crate::embedding::onnx::cpu_session;
use crate::embedding::vectors::l2_normalize;

/// The most word pieces the model can place, its start and end marks included.
const MAX_TOKENS: usize = 512;

/// How the tokenizer's word pieces write a space.
const SPACE: &str = "\u{2581}";

/// The model knows no word of a text: it reads only Latin script.
#[derive(Debug, Error)]
#[error("The listening model cannot read \"{text}\"")]
pub struct UnreadableWords {
    pub text: String,
}

pub struct TextEncoder {
    session: RefCell<Session>,
    tokenizer: Tokenizer,
    meaningless: Meaningless,
}

/// The word pieces that say nothing about a text.
struct Meaningless {
    start: i64,
    end: i64,
    unknown: i64,
    space: i64,
}

impl TextEncoder {
    /// Load the text half alone, downloading it on first use.
    pub fn load() -> Result<Self> {
        let model = model_files::TEXT_ENCODER.locate()?;
        let tokenizer = Tokenizer::from_file(model_files::TOKENIZER.locate()?)
            .map_err(|e| anyhow!("Failed to load the listening model's tokenizer: {e}"))?;
        Ok(Self {
            session: RefCell::new(cpu_session(&model)?),
            meaningless: Meaningless::of(&tokenizer)?,
            tokenizer,
        })
    }

    /// Embed `text` at unit length. Fails with [`UnreadableWords`] when the
    /// model knows none of it.
    pub fn encode_text(&self, text: &str) -> Result<Vec<f32>> {
        let ids = self.token_ids(text)?;
        if self.meaningless.is_all_of(&ids) {
            return Err(UnreadableWords {
                text: text.to_string(),
            }
            .into());
        }
        let input = Tensor::from_array((vec![1, ids.len() as i64], ids))?;
        let mut session = self.session.borrow_mut();
        let outputs = session
            .run(ort::inputs! { "input_ids" => input })
            .context("The listening model could not read the text")?;
        Ok(l2_normalize(read_vector(
            &outputs,
            "matching",
            MATCHING_DIM,
        )?))
    }

    fn token_ids(&self, text: &str) -> Result<Vec<i64>> {
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|e| anyhow!("Failed to split the text into words: {e}"))?;
        let ids = encoding.get_ids().iter().map(|&id| i64::from(id)).collect();
        Ok(shortened(ids))
    }
}

/// The start of a text too long for the model, still closed by its end mark.
fn shortened(mut ids: Vec<i64>) -> Vec<i64> {
    if ids.len() > MAX_TOKENS {
        ids.drain(MAX_TOKENS - 1..ids.len() - 1);
    }
    ids
}

impl Meaningless {
    fn of(tokenizer: &Tokenizer) -> Result<Self> {
        let id = |piece: &str| {
            tokenizer
                .token_to_id(piece)
                .map(i64::from)
                .with_context(|| format!("The tokenizer has no {piece:?}"))
        };
        Ok(Self {
            start: id("<s>")?,
            end: id("</s>")?,
            unknown: id("<unk>")?,
            space: id(SPACE)?,
        })
    }

    fn is_all_of(&self, ids: &[i64]) -> bool {
        ids.iter()
            .all(|id| [self.start, self.end, self.unknown, self.space].contains(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::saved_vectors::SavedVectors;
    use crate::embedding::vectors::cosine_similarity;

    #[test]
    fn a_text_too_long_for_the_model_keeps_its_start_and_its_end_mark() {
        let ids: Vec<i64> = (0..600).collect();

        let shortened = shortened(ids);

        assert_eq!(shortened.len(), MAX_TOKENS);
        assert_eq!(shortened[510..], [510, 599]);
    }

    #[test]
    #[ignore = "requires the listening model's files"]
    fn texts_embed_as_in_pytorch() {
        let encoder = TextEncoder::load().unwrap();

        for saved in SavedVectors::load().texts {
            let embedding = encoder.encode_text(&saved.text).unwrap();
            let cosine = cosine_similarity(&embedding, &saved.matching);
            assert!(cosine >= 0.9999, "{:?}: {cosine}", saved.text);
        }
    }

    #[test]
    #[ignore = "requires the listening model's files"]
    fn a_text_in_another_script_is_reported_as_unreadable() {
        let encoder = TextEncoder::load().unwrap();

        for text in ["海の歌", "Песня о море", "  "] {
            let error = encoder.encode_text(text).unwrap_err();
            assert!(error.is::<UnreadableWords>(), "{text:?}: {error}");
        }
    }

    #[test]
    #[ignore = "requires the listening model's files"]
    fn a_text_partly_in_another_script_is_read() {
        let encoder = TextEncoder::load().unwrap();

        assert!(encoder.encode_text("piano 海").is_ok());
    }

    #[test]
    #[ignore = "requires the listening model's files"]
    fn a_very_long_text_is_read() {
        let encoder = TextEncoder::load().unwrap();

        assert!(encoder.encode_text(&"slow piano ".repeat(600)).is_ok());
    }
}

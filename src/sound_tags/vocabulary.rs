//! The terms a sound tag can be: shipped with the app, each with the group it
//! is shown under and the likeness a song needs to have it.

use std::collections::HashSet;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// The vocabulary shipped with this release.
const SHIPPED: &str = include_str!("vocabulary.toml");

/// One vetted term.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Term {
    pub text: String,
    pub group: String,
    /// The CLAP likeness at or above which a song has this sound.
    pub threshold: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vocabulary {
    terms: Vec<Term>,
}

#[derive(Deserialize)]
struct VocabularyFile {
    term: Vec<Term>,
}

impl Vocabulary {
    /// The vocabulary that ships with this release.
    pub fn shipped() -> Self {
        Self::parse(SHIPPED).expect("the shipped sound vocabulary is valid")
    }

    /// Read a vocabulary file. Every term needs a group and a threshold, and
    /// no two terms may share a name, ignoring case.
    pub fn parse(text: &str) -> Result<Self> {
        let file: VocabularyFile =
            toml::from_str(text).context("Failed to read the sound vocabulary")?;
        reject_duplicates(&file.term)?;
        Ok(Self { terms: file.term })
    }

    /// Every term, in the file's order.
    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    /// The term named `text`, ignoring case.
    pub fn term(&self, text: &str) -> Option<&Term> {
        self.terms
            .iter()
            .find(|term| term.text.eq_ignore_ascii_case(text))
    }
}

fn reject_duplicates(terms: &[Term]) -> Result<()> {
    let mut seen = HashSet::new();
    for term in terms {
        if !seen.insert(term.text.to_lowercase()) {
            bail!("The sound vocabulary lists \"{}\" twice", term.text);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_a_term_listed_twice_in_any_case() {
        let text = r#"
            [[term]]
            text = "piano"
            group = "Instruments"
            threshold = 0.2
            [[term]]
            text = "Piano"
            group = "Instruments"
            threshold = 0.3
        "#;

        let error = Vocabulary::parse(text).unwrap_err();

        assert!(error.to_string().contains("twice"), "{error}");
    }

    #[test]
    fn rejects_a_term_without_a_threshold() {
        let text = r#"
            [[term]]
            text = "piano"
            group = "Instruments"
        "#;

        let error = Vocabulary::parse(text).unwrap_err();

        assert!(format!("{error:#}").contains("threshold"), "{error:#}");
    }

    #[test]
    fn the_shipped_vocabulary_loads() {
        assert!(!Vocabulary::shipped().terms().is_empty());
    }
}

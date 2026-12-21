//! Labels: one row per track and label, holding how the pair came to exist and
//! how well the user judges the track to fit the label.

use anyhow::{Result, bail};
use std::fmt;

/// How a (track, label) pair came to exist. Fixed once the row is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    /// Seeded when the label was first generated.
    Original,
    /// Proposed by the classifier.
    Suggested,
    /// Added by the user without a suggestion.
    Assigned,
}

impl Provenance {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Suggested => "suggested",
            Self::Assigned => "assigned",
        }
    }

    pub(crate) fn from_column(value: &str) -> Self {
        match value {
            "original" => Self::Original,
            "suggested" => Self::Suggested,
            _ => Self::Assigned,
        }
    }
}

/// How well a track fits a label, on the user's 1–5 scale:
/// 5 perfect example, 4 belongs but not perfect, 3 partly belongs,
/// 2 mostly not, 1 does not belong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fit(u8);

impl Fit {
    /// What a seeded label starts at: belongs, not yet vetted as perfect.
    pub const SEED: Fit = Fit(4);
    /// What a label the user adds starts at, unless they say otherwise.
    pub const ASSIGNED: Fit = Fit(5);

    pub fn new(value: u8) -> Result<Self> {
        if !(1..=5).contains(&value) {
            bail!("A fit must be from 1 to 5, got {value}");
        }
        Ok(Self(value))
    }

    pub fn value(self) -> u8 {
        self.0
    }

    /// The part this fit plays in training.
    pub fn role(self) -> Example {
        match self.0 {
            4..=5 => Example::Positive,
            3 => Example::Partly,
            _ => Example::Negative,
        }
    }

    pub(crate) fn from_column(value: Option<i64>) -> Option<Self> {
        value.map(|v| Self(v as u8))
    }
}

impl fmt::Display for Fit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// What a track teaches about a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Example {
    Positive,
    /// Teaches halfway. Neither answer is wrong for it, so it never measures.
    Partly,
    Negative,
}

/// One track's training examples, by label name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LabelExamples {
    pub positives: Vec<String>,
    pub partly: Vec<String>,
    pub negatives: Vec<String>,
    /// Labels whose row has no fit: not an example of any kind.
    pub unrated: Vec<String>,
}

impl LabelExamples {
    /// Whether the track is an example of any of `labels`.
    pub fn teaches_any(&self, labels: &[String]) -> bool {
        [&self.positives, &self.partly, &self.negatives]
            .into_iter()
            .flatten()
            .any(|name| labels.contains(name))
    }

    /// What the track teaches about `label`: nothing when its row is unrated,
    /// and that it does not belong when it has no row at all.
    pub fn role_for(&self, label: &str) -> Option<Example> {
        let holds = |names: &[String]| names.iter().any(|name| name == label);
        if holds(&self.unrated) {
            None
        } else if holds(&self.positives) {
            Some(Example::Positive)
        } else if holds(&self.partly) {
            Some(Example::Partly)
        } else {
            Some(Example::Negative)
        }
    }

    pub(crate) fn add(&mut self, label: String, fit: Option<Fit>) {
        let names = match fit.map(Fit::role) {
            Some(Example::Positive) => &mut self.positives,
            Some(Example::Partly) => &mut self.partly,
            Some(Example::Negative) => &mut self.negatives,
            None => &mut self.unrated,
        };
        names.push(label);
    }

    pub(crate) fn has_rated_label(&self) -> bool {
        !(self.positives.is_empty() && self.partly.is_empty() && self.negatives.is_empty())
    }
}

/// Who set a fit, as recorded in the label history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventSource {
    Seed,
    User,
    Migration,
    /// Membership of a training playlist in the home library changed.
    Sync,
}

impl EventSource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Seed => "seed",
            Self::User => "user",
            Self::Migration => "migration",
            Self::Sync => "sync",
        }
    }
}

/// One label on one track.
#[derive(Debug, Clone, PartialEq)]
pub struct Label {
    pub name: String,
    pub provenance: Provenance,
    /// `None` until someone judges the pair.
    pub fit: Option<Fit>,
    /// Whether the user has set this fit, rather than it coming from a seed
    /// or the migration.
    pub reviewed: bool,
}

impl Label {
    /// Whether the fit makes this a positive training example.
    pub fn is_positive(&self) -> bool {
        self.role() == Some(Example::Positive)
    }

    /// Whether the user judged the track not to belong.
    pub fn is_negative(&self) -> bool {
        self.role() == Some(Example::Negative)
    }

    /// Whether the user judged the track to belong only partly.
    pub fn is_partly(&self) -> bool {
        self.role() == Some(Example::Partly)
    }

    /// Whether the track counts as belonging to the label, fully or partly: a
    /// fit of 3 or more, or a suggestion nobody has rated yet.
    pub fn belongs(&self) -> bool {
        match self.role() {
            Some(role) => role != Example::Negative,
            None => self.provenance == Provenance::Suggested,
        }
    }

    fn role(&self) -> Option<Example> {
        self.fit.map(Fit::role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_fit_has_one_training_role() {
        let cases = [
            (1, Example::Negative),
            (2, Example::Negative),
            (3, Example::Partly),
            (4, Example::Positive),
            (5, Example::Positive),
        ];
        for (fit, role) in cases {
            assert_eq!(Fit::new(fit).unwrap().role(), role, "fit {fit}");
        }
    }

    #[test]
    fn a_label_with_no_fit_is_not_an_example() {
        let mut examples = LabelExamples::default();
        examples.add("STILL".into(), None);

        assert_eq!(examples.role_for("STILL"), None);
    }

    #[test]
    fn a_label_with_no_row_is_a_negative_example() {
        let mut examples = LabelExamples::default();
        examples.add("FLOWING".into(), Some(Fit::SEED));

        assert_eq!(examples.role_for("STACATO"), Some(Example::Negative));
    }
}

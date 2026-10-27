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
/// 5 perfect example, 4 belongs but not perfect, 3 borderline,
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

    /// The part this fit plays in training, if any. Borderline is excluded.
    pub fn role(self) -> Option<Example> {
        match self.0 {
            4..=5 => Some(Example::Positive),
            1..=2 => Some(Example::Negative),
            _ => None,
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

/// A training example's polarity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Example {
    Positive,
    Negative,
}

/// One track's training examples, by label name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LabelExamples {
    pub positives: Vec<String>,
    pub negatives: Vec<String>,
}

impl LabelExamples {
    pub fn is_empty(&self) -> bool {
        self.positives.is_empty() && self.negatives.is_empty()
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
        self.fit.and_then(Fit::role) == Some(Example::Positive)
    }

    /// Whether the track counts as belonging to the label: a positive fit, or
    /// a suggestion nobody has rated yet.
    pub fn belongs(&self) -> bool {
        match self.fit {
            Some(_) => self.is_positive(),
            None => self.provenance == Provenance::Suggested,
        }
    }
}

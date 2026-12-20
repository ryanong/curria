//! A song an update could not read, and why, for the user to put right.

use std::path::Path;

use crate::catalog::home::{SkipReason, SkippedEntry};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableSong {
    /// What the user knows it by: a file name, or what the home calls it.
    pub name: String,
    pub reason: UnreadableReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnreadableReason {
    /// The file is not where the home says it is.
    Missing,
    /// The home lists it with no file on this computer, e.g. streaming.
    NotOnThisComputer,
    /// The file is copy-protected (DRM).
    Protected,
    /// The file is there but could not be read.
    Damaged(String),
}

impl UnreadableSong {
    pub fn damaged(path: &str, reason: String) -> Self {
        Self {
            name: file_name(path),
            reason: UnreadableReason::Damaged(reason),
        }
    }
}

impl From<&SkippedEntry> for UnreadableSong {
    fn from(skipped: &SkippedEntry) -> Self {
        let reason = match &skipped.reason {
            SkipReason::FileNotFound => UnreadableReason::Missing,
            SkipReason::CloudOnly => UnreadableReason::NotOnThisComputer,
            SkipReason::Protected => UnreadableReason::Protected,
            SkipReason::Unreadable(reason) => UnreadableReason::Damaged(reason.clone()),
        };
        Self {
            name: file_name(&skipped.entry),
            reason,
        }
    }
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(
        || path.to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

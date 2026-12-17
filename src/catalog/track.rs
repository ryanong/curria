//! A track, split along the line between what the audio is and what its tags
//! say about it.
//!
//! Only [`AudioSource`] crosses into the embedding, feature and modeling
//! contexts. Tag-derived metadata lives in [`TrackTags`], which those contexts
//! never receive, so no tag value can reach the classifier.

use rusqlite::types::{FromSql, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use serde::{Deserialize, Serialize};
use std::fmt;

/// A track's identity: the `tracks.id` primary key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TrackId(pub i64);

impl fmt::Display for TrackId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl ToSql for TrackId {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        self.0.to_sql()
    }
}

impl FromSql for TrackId {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        i64::column_result(value).map(TrackId)
    }
}

/// The audio a track refers to: everything the derived contexts may know.
#[derive(Debug, Clone, PartialEq)]
pub struct AudioSource {
    pub id: TrackId,
    pub path: String,
    pub duration_secs: Option<f64>,
}

/// Tag-derived metadata, for display and filtering only.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TrackTags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub composer: Option<String>,
    pub genre: Option<String>,
    pub year: Option<i32>,
    pub track_number: Option<i32>,
    pub disc_number: Option<i32>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub rating: Option<i32>,
    pub custom_tags: Option<String>,
    pub color_label: Option<String>,
    pub play_count: Option<i32>,
}

/// A catalog track: its audio, its tags, and the hash of its file.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub source: AudioSource,
    pub tags: TrackTags,
    pub file_hash: Option<String>,
}

impl Track {
    pub fn id(&self) -> TrackId {
        self.source.id
    }

    pub fn path(&self) -> &str {
        &self.source.path
    }

    /// The title, or the path when the file carried no title tag.
    pub fn display_title(&self) -> &str {
        self.tags.title.as_deref().unwrap_or(&self.source.path)
    }
}

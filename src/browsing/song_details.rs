//! One song, with what is known about it beyond its row.

use crate::catalog::TrackId;
use crate::sets::SongPlace;
use crate::sound_tags::membership::SongSound;

/// What the song details panel shows beyond the song's own row.
#[derive(Debug, Clone, PartialEq)]
pub struct SongDetails {
    pub track_id: TrackId,
    /// When it joined the library, as SQLite wrote it (UTC).
    pub added_at: String,
    /// Every saved sound tag, most alike first.
    pub sounds: Vec<SongSound>,
    pub sets: Vec<SongPlace>,
}

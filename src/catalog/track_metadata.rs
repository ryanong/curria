//! The normalized metadata every home adapter produces for a track.

/// Normalized track metadata, whichever home it came from.
///
/// Every field here is tag-derived and exists for display and filtering only.
/// None of it may be used as a classifier input: tag availability is
/// determined by file provenance, not by audio content.
#[derive(Debug, Clone, Default)]
pub struct TrackMetadata {
    pub path: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub album_artist: Option<String>,
    pub composer: Option<String>,
    pub genre: Option<String>,
    /// The genre the home keeps in its own library, apart from the file's.
    /// `None` for homes whose only genre is the file's.
    pub home_genre: Option<String>,
    pub year: Option<i32>,
    pub track_number: Option<i32>,
    pub disc_number: Option<i32>,
    pub bpm: Option<f64>,
    pub key: Option<String>,
    pub rating: Option<i32>,
    pub custom_tags: Option<Vec<String>>,
    pub duration_secs: Option<f64>,
    pub color_label: Option<String>,
    pub play_count: Option<i32>,
}

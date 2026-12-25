//! Reading metadata from audio files' embedded tags, for homes whose only
//! metadata is the files themselves.

use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, ItemKey, Tag};
use std::path::Path;

use crate::catalog::track_metadata::TrackMetadata;

/// Audio file extensions a home may hold.
const AUDIO_EXTENSIONS: &[&str] = &["mp3", "wav", "aiff", "aif", "flac", "m4a", "aac"];

pub(crate) fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| AUDIO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
}

/// Read embedded tags from any supported container (ID3v2 in MP3/AIFF,
/// MP4 atoms in M4A/AAC, Vorbis comments in FLAC, RIFF INFO in WAV).
pub(crate) fn read_file_tags(path: &Path) -> TrackMetadata {
    let mut meta = TrackMetadata {
        path: path.to_string_lossy().to_string(),
        ..Default::default()
    };

    let Ok(tagged) = lofty::read_from_path(path) else {
        return meta;
    };

    meta.duration_secs = Some(tagged.properties().duration().as_secs_f64());

    // Prefer the primary tag, but fall back to any other tag present.
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());
    let Some(tag) = tag else {
        return meta;
    };

    meta.title = tag.title().map(|c| c.to_string());
    meta.artist = tag.artist().map(|c| c.to_string());
    meta.album = tag.album().map(|c| c.to_string());
    meta.genre = tag.genre().map(|c| c.to_string());

    // Extended tag fields. `lofty` resolves each `ItemKey` to the right
    // underlying frame/atom/comment per container, so ID3v2, MP4 atoms,
    // Vorbis comments and RIFF INFO are all covered by the same lookup.
    //
    // Only these named keys are read. Container-specific identity atoms (for
    // example the `account_id` purchaser email present in some MP4 files) are
    // never touched, so no personally identifying tag content enters the
    // database.
    meta.album_artist = tag
        .get_string(ItemKey::AlbumArtist)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    meta.composer = tag
        .get_string(ItemKey::Composer)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    meta.year = tag
        .get_string(ItemKey::Year)
        .or_else(|| tag.get_string(ItemKey::RecordingDate))
        .or_else(|| tag.get_string(ItemKey::ReleaseDate))
        .and_then(parse_year);

    meta.track_number = tag
        .get_string(ItemKey::TrackNumber)
        .and_then(parse_leading_number);

    meta.disc_number = tag
        .get_string(ItemKey::DiscNumber)
        .and_then(parse_leading_number);

    meta.bpm = tag
        .get_string(ItemKey::Bpm)
        .or_else(|| tag.get_string(ItemKey::IntegerBpm))
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|b| *b > 0.0);

    meta.key = tag
        .get_string(ItemKey::InitialKey)
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());

    meta.rating = star_rating(tag);

    meta
}

/// The file's first rating as 1 to 5 stars, the scale Rekordbox uses too.
fn star_rating(tag: &Tag) -> Option<i32> {
    tag.ratings()
        .next()
        .map(|popularimeter| i32::from(u8::from(popularimeter.rating)))
}

/// The genre tag of an audio file, or `None` when it has none or cannot be
/// read. The file is the source of truth for genre, whatever the home.
pub fn read_file_genre(path: &Path) -> Option<String> {
    let tagged = lofty::read_from_path(path).ok()?;
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag())?;
    tag.genre()
        .map(|genre| genre.trim().to_string())
        .filter(|genre| !genre.is_empty())
}

/// The file's genre, falling back to the one the home holds.
#[cfg(any(feature = "rekordbox", feature = "traktor", feature = "apple-music"))]
pub(crate) fn genre_preferring_file(path: &Path, home_genre: Option<String>) -> Option<String> {
    read_file_genre(path).or(home_genre)
}

/// Parse a year from a tag value, tolerating full dates like `1998-04-21`.
fn parse_year(raw: &str) -> Option<i32> {
    let digits: String = raw
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<i32>().ok().filter(|y| *y > 0)
}

/// Parse a leading integer from a tag value, tolerating `3/12` forms.
fn parse_leading_number(raw: &str) -> Option<i32> {
    let digits: String = raw
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse::<i32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lofty::tag::TagType;
    use lofty::tag::items::popularimeter::{Popularimeter, StarRating};

    #[test]
    fn a_rating_is_read_as_stars() {
        let mut tag = Tag::new(TagType::Id3v2);
        tag.insert_text(
            ItemKey::Popularimeter,
            Popularimeter::musicbee(StarRating::Four, 0).to_string(),
        );

        assert_eq!(star_rating(&tag), Some(4));
    }
}

/// Every audio file under `dir`, at any depth, in path order. Hidden files
/// and folders are left out.
pub(crate) fn audio_files_under(dir: &Path) -> anyhow::Result<Vec<std::path::PathBuf>> {
    use anyhow::Context as _;
    let mut paths = std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read directory: {}", dir.display()))?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<std::io::Result<Vec<_>>>()?;
    paths.retain(|path| {
        !path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'))
    });
    paths.sort();
    let mut files = Vec::new();
    for path in paths {
        if path.is_dir() {
            files.extend(audio_files_under(&path)?);
        } else if is_audio_file(&path) {
            files.push(path);
        }
    }
    Ok(files)
}

use anyhow::{Context, Result};
use lofty::file::{AudioFile, TaggedFileExt};
use lofty::tag::{Accessor, ItemKey};
use std::path::Path;

/// Normalized track metadata produced by all import sources.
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

// ── Rekordbox XML Parser ────────────────────────────────────────────────

/// Parse a Rekordbox XML library export file.
pub fn parse_rekordbox_xml(path: &Path) -> Result<Vec<TrackMetadata>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read Rekordbox XML: {}", path.display()))?;

    let mut tracks = Vec::new();
    let mut reader = quick_xml::Reader::from_str(&content);
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Empty(ref e))
            | Ok(quick_xml::events::Event::Start(ref e))
                if e.name().as_ref() == b"TRACK" =>
            {
                let mut meta = TrackMetadata::default();
                for attr in e.attributes().flatten() {
                    let key = std::str::from_utf8(attr.key.as_ref()).unwrap_or("");
                    let val = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                    match key {
                        "Location" => meta.path = decode_rekordbox_path(&val),
                        "Name" => meta.title = Some(val),
                        "Artist" => meta.artist = Some(val),
                        "Album" => meta.album = Some(val),
                        "Genre" => meta.genre = Some(val),
                        "AverageBpm" => meta.bpm = val.parse().ok(),
                        "Tonality" => meta.key = Some(val),
                        "Rating" => meta.rating = val.parse().ok(),
                        "TotalTime" => meta.duration_secs = val.parse().ok(),
                        "Colour" => meta.color_label = Some(val),
                        "PlayCount" => meta.play_count = val.parse().ok(),
                        _ => {}
                    }
                }
                if !meta.path.is_empty() {
                    tracks.push(meta);
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => eprintln!("Warning: XML parse error: {e}"),
            _ => {}
        }
        buf.clear();
    }

    Ok(tracks)
}

/// Decode Rekordbox URL-encoded file paths (file://localhost/...).
fn decode_rekordbox_path(raw: &str) -> String {
    let path = raw
        .strip_prefix("file://localhost")
        .unwrap_or(raw);
    // Basic percent-decoding
    let mut result = String::new();
    let mut chars = path.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            } else {
                result.push('%');
                result.push_str(&hex);
            }
        } else {
            result.push(c);
        }
    }
    result
}

// ── Traktor NML Parser ──────────────────────────────────────────────────

/// Parse a Traktor NML collection file.
pub fn parse_traktor_nml(path: &Path) -> Result<Vec<TrackMetadata>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read Traktor NML: {}", path.display()))?;

    let mut tracks = Vec::new();
    let mut reader = quick_xml::Reader::from_str(&content);
    let mut buf = Vec::new();

    let mut current: Option<TrackMetadata> = None;

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(ref e)) => {
                let name = e.name();
                match name.as_ref() {
                    b"ENTRY" => {
                        let mut meta = TrackMetadata::default();
                        for attr in e.attributes().flatten() {
                            let key = std::str::from_utf8(attr.key.as_ref()).unwrap_or("");
                            let val = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                            match key {
                                "TITLE" => meta.title = Some(val),
                                "ARTIST" => meta.artist = Some(val),
                                _ => {}
                            }
                        }
                        current = Some(meta);
                    }
                    b"LOCATION" if current.is_some() => {
                        let meta = current.as_mut().unwrap();
                        let mut dir = String::new();
                        let mut file = String::new();
                        let mut volume = String::new();
                        for attr in e.attributes().flatten() {
                            let key = std::str::from_utf8(attr.key.as_ref()).unwrap_or("");
                            let val = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                            match key {
                                "DIR" => dir = val.replace("/:","/" ),
                                "FILE" => file = val,
                                "VOLUME" => volume = val,
                                _ => {}
                            }
                        }
                        meta.path = format!("{}{}{}", volume, dir, file);
                    }
                    b"INFO" if current.is_some() => {
                        let meta = current.as_mut().unwrap();
                        for attr in e.attributes().flatten() {
                            let key = std::str::from_utf8(attr.key.as_ref()).unwrap_or("");
                            let val = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                            match key {
                                "GENRE" => meta.genre = Some(val),
                                "KEY" => meta.key = Some(val),
                                "PLAYTIME" => meta.duration_secs = val.parse().ok(),
                                "PLAYCOUNT" => meta.play_count = val.parse().ok(),
                                "RANKING" => meta.rating = val.parse().ok(),
                                _ => {}
                            }
                        }
                    }
                    b"TEMPO" if current.is_some() => {
                        let meta = current.as_mut().unwrap();
                        for attr in e.attributes().flatten() {
                            let key = std::str::from_utf8(attr.key.as_ref()).unwrap_or("");
                            let val = attr.normalized_value(quick_xml::XmlVersion::Implicit1_0).unwrap_or_default().to_string();
                            if key == "BPM" {
                                meta.bpm = val.parse().ok();
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(quick_xml::events::Event::End(ref e)) if e.name().as_ref() == b"ENTRY" => {
                if let Some(meta) = current.take() {
                    if !meta.path.is_empty() {
                        tracks.push(meta);
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => eprintln!("Warning: NML parse error: {e}"),
            _ => {}
        }
        buf.clear();
    }

    Ok(tracks)
}

// ── iTunes XML Parser ───────────────────────────────────────────────────

/// Parse an iTunes Music Library XML file (plist format).
pub fn parse_itunes_xml(path: &Path) -> Result<Vec<TrackMetadata>> {
    let content = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read iTunes XML: {}", path.display()))?;

    let mut tracks = Vec::new();
    let mut reader = quick_xml::Reader::from_str(&content);
    let mut buf = Vec::new();

    // iTunes XML is a plist with nested <dict> elements.
    // Track entries are inside the top-level "Tracks" dict.
    let mut in_tracks_dict = false;
    let mut in_track_dict = false;
    let mut depth = 0;
    let mut current_key = String::new();
    let mut current_meta = TrackMetadata::default();
    let mut reading_key = false;
    let mut reading_value = false;
    let mut value_tag = String::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(quick_xml::events::Event::Start(ref e)) => {
                let name = std::str::from_utf8(e.name().as_ref())
                    .unwrap_or("")
                    .to_string();

                if name == "dict" {
                    depth += 1;
                    if in_tracks_dict && depth == 3 {
                        in_track_dict = true;
                        current_meta = TrackMetadata::default();
                    }
                } else if name == "key" {
                    reading_key = true;
                } else if in_track_dict
                    && (name == "string" || name == "integer" || name == "real")
                {
                    reading_value = true;
                    value_tag = name;
                }
            }
            Ok(quick_xml::events::Event::End(ref e)) => {
                let name = std::str::from_utf8(e.name().as_ref())
                    .unwrap_or("")
                    .to_string();

                if name == "dict" {
                    if in_track_dict && depth == 3 {
                        in_track_dict = false;
                        if !current_meta.path.is_empty() {
                            tracks.push(current_meta.clone());
                        }
                    }
                    depth -= 1;
                } else if name == "key" {
                    reading_key = false;
                } else if reading_value {
                    reading_value = false;
                    value_tag.clear();
                }
            }
            Ok(quick_xml::events::Event::Text(ref e)) => {
                let text = String::from_utf8_lossy(e.as_ref()).to_string();
                if reading_key {
                    current_key = text.clone();
                    if text == "Tracks" && depth == 1 {
                        in_tracks_dict = true;
                    }
                } else if reading_value && in_track_dict {
                    match current_key.as_str() {
                        "Location" => {
                            current_meta.path = decode_itunes_path(&text);
                        }
                        "Name" => current_meta.title = Some(text),
                        "Artist" => current_meta.artist = Some(text),
                        "Album" => current_meta.album = Some(text),
                        "Genre" => current_meta.genre = Some(text),
                        "BPM" => current_meta.bpm = text.parse().ok(),
                        "Rating" => {
                            // iTunes rating is 0-100, normalize to 0-5
                            current_meta.rating =
                                text.parse::<i32>().ok().map(|r| r / 20);
                        }
                        "Total Time" => {
                            // iTunes stores milliseconds
                            current_meta.duration_secs =
                                text.parse::<f64>().ok().map(|ms| ms / 1000.0);
                        }
                        "Play Count" => current_meta.play_count = text.parse().ok(),
                        _ => {}
                    }
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => eprintln!("Warning: iTunes XML parse error: {e}"),
            _ => {}
        }
        buf.clear();
    }

    Ok(tracks)
}

/// Decode iTunes URL-encoded file paths.
fn decode_itunes_path(raw: &str) -> String {
    let path = raw
        .strip_prefix("file://")
        .unwrap_or(raw);
    // Basic percent-decoding
    let mut result = String::new();
    let mut chars = path.chars();
    while let Some(c) = chars.next() {
        if c == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                result.push(byte as char);
            } else {
                result.push('%');
                result.push_str(&hex);
            }
        } else {
            result.push(c);
        }
    }
    result
}

// ── Raw ID3 Scanner ─────────────────────────────────────────────────────

/// Audio file extensions to scan for.
const AUDIO_EXTENSIONS: &[&str] = &["mp3", "wav", "aiff", "aif", "flac", "m4a", "aac"];

/// Recursively scan a directory for audio files and read their embedded tags.
pub fn scan_directory_id3(dir: &Path) -> Result<Vec<TrackMetadata>> {
    let mut tracks = Vec::new();
    scan_dir_recursive(dir, &mut tracks)?;
    Ok(tracks)
}

fn scan_dir_recursive(dir: &Path, tracks: &mut Vec<TrackMetadata>) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read directory: {}", dir.display()))?;

    for entry in entries {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            scan_dir_recursive(&path, tracks)?;
        } else if is_audio_file(&path) {
            let meta = read_file_tags(&path);
            tracks.push(meta);
        }
    }

    Ok(())
}

fn is_audio_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| AUDIO_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
}

/// Read embedded tags from any supported container (ID3v2 in MP3/AIFF,
/// MP4 atoms in M4A/AAC, Vorbis comments in FLAC, RIFF INFO in WAV).
fn read_file_tags(path: &Path) -> TrackMetadata {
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
        .get_string(&ItemKey::AlbumArtist)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    meta.composer = tag
        .get_string(&ItemKey::Composer)
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty());

    meta.year = tag
        .get_string(&ItemKey::Year)
        .or_else(|| tag.get_string(&ItemKey::RecordingDate))
        .or_else(|| tag.get_string(&ItemKey::ReleaseDate))
        .and_then(parse_year);

    meta.track_number = tag
        .get_string(&ItemKey::TrackNumber)
        .and_then(parse_leading_number);

    meta.disc_number = tag
        .get_string(&ItemKey::DiscNumber)
        .and_then(parse_leading_number);

    meta.bpm = tag
        .get_string(&ItemKey::Bpm)
        .or_else(|| tag.get_string(&ItemKey::IntegerBpm))
        .and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|b| *b > 0.0);

    meta.key = tag
        .get_string(&ItemKey::InitialKey)
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());

    meta.rating = tag
        .get_string(&ItemKey::Popularimeter)
        .and_then(|v| v.trim().parse::<i32>().ok());

    meta
}

/// Parse a year from a tag value, tolerating full dates like `1998-04-21`.
fn parse_year(raw: &str) -> Option<i32> {
    let digits: String = raw.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<i32>().ok().filter(|y| *y > 0)
}

/// Parse a leading integer from a tag value, tolerating `3/12` forms.
fn parse_leading_number(raw: &str) -> Option<i32> {
    let digits: String = raw.trim().chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<i32>().ok()
}

// ── Merge Logic ─────────────────────────────────────────────────────────

/// Merge two TrackMetadata records, preferring the richer source (more non-None fields).
pub fn merge_metadata(existing: &TrackMetadata, incoming: &TrackMetadata) -> TrackMetadata {
    let existing_richness = count_fields(existing);
    let incoming_richness = count_fields(incoming);

    let (primary, secondary) = if incoming_richness >= existing_richness {
        (incoming, existing)
    } else {
        (existing, incoming)
    };

    TrackMetadata {
        path: primary.path.clone(),
        title: primary.title.clone().or_else(|| secondary.title.clone()),
        artist: primary.artist.clone().or_else(|| secondary.artist.clone()),
        album: primary.album.clone().or_else(|| secondary.album.clone()),
        album_artist: primary
            .album_artist
            .clone()
            .or_else(|| secondary.album_artist.clone()),
        composer: primary.composer.clone().or_else(|| secondary.composer.clone()),
        genre: primary.genre.clone().or_else(|| secondary.genre.clone()),
        year: primary.year.or(secondary.year),
        track_number: primary.track_number.or(secondary.track_number),
        disc_number: primary.disc_number.or(secondary.disc_number),
        bpm: primary.bpm.or(secondary.bpm),
        key: primary.key.clone().or_else(|| secondary.key.clone()),
        rating: primary.rating.or(secondary.rating),
        custom_tags: primary
            .custom_tags
            .clone()
            .or_else(|| secondary.custom_tags.clone()),
        duration_secs: primary.duration_secs.or(secondary.duration_secs),
        color_label: primary
            .color_label
            .clone()
            .or_else(|| secondary.color_label.clone()),
        play_count: primary.play_count.or(secondary.play_count),
    }
}

fn count_fields(meta: &TrackMetadata) -> usize {
    let mut count = 0;
    if meta.title.is_some() { count += 1; }
    if meta.artist.is_some() { count += 1; }
    if meta.album.is_some() { count += 1; }
    if meta.album_artist.is_some() { count += 1; }
    if meta.composer.is_some() { count += 1; }
    if meta.genre.is_some() { count += 1; }
    if meta.year.is_some() { count += 1; }
    if meta.track_number.is_some() { count += 1; }
    if meta.disc_number.is_some() { count += 1; }
    if meta.bpm.is_some() { count += 1; }
    if meta.key.is_some() { count += 1; }
    if meta.rating.is_some() { count += 1; }
    if meta.custom_tags.is_some() { count += 1; }
    if meta.duration_secs.is_some() { count += 1; }
    if meta.color_label.is_some() { count += 1; }
    if meta.play_count.is_some() { count += 1; }
    count
}

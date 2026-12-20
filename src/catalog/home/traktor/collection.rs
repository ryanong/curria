//! Reading the tracks in an NML file's `COLLECTION`, and setting their genre.

use anyhow::{Result, anyhow};

use crate::catalog::home::file_tags::genre_preferring_file;
use crate::catalog::home::traktor::location::TraktorLocation;
use crate::catalog::home::traktor::nml::Element;
use crate::catalog::home::{
    HomeSnapshot, HomeTrack, HomeTrackId, SkipReason, SkippedEntry, is_protected_file,
};
use crate::catalog::track_metadata::TrackMetadata;

/// Traktor's `RANKING` for one star; five stars is 255.
const RANKING_PER_STAR: i32 = 51;

pub fn read_tracks(collection: &Element, snapshot: &mut HomeSnapshot) {
    for entry in collection.elements().filter(|e| e.name == "ENTRY") {
        let Some(location) = location_of(entry) else {
            continue;
        };
        match local_file(&location) {
            Ok(path) => snapshot.tracks.push(HomeTrack {
                id: HomeTrackId(location.key()),
                metadata: metadata(entry, &path),
            }),
            Err(reason) => snapshot.skipped.push(SkippedEntry {
                entry: describe(entry, &location),
                reason,
            }),
        }
    }
}

/// Give the entry for `track` this genre, changing only its `INFO` tag.
pub fn set_genre(collection: &mut Element, track: &HomeTrackId, genre: &str) -> Result<()> {
    let entry = collection
        .elements_mut()
        .filter(|e| e.name == "ENTRY")
        .find(|entry| location_of(entry).is_some_and(|location| location.key() == track.0))
        .ok_or_else(|| anyhow!("No track '{}' in the Traktor collection", track.0))?;
    match entry.child_mut("INFO") {
        Some(info) => info.set_attribute("GENRE", genre),
        None => entry.push(Element::new("INFO", &[("GENRE", genre)])),
    }
    Ok(())
}

fn location_of(entry: &Element) -> Option<TraktorLocation> {
    let location = entry.child("LOCATION")?;
    Some(TraktorLocation {
        volume: location.attribute("VOLUME")?.to_string(),
        dir: location.attribute("DIR")?.to_string(),
        file: location.attribute("FILE")?.to_string(),
    })
}

fn local_file(location: &TraktorLocation) -> Result<std::path::PathBuf, SkipReason> {
    if location.is_streaming() {
        return Err(SkipReason::CloudOnly);
    }
    let path = location.path();
    if is_protected_file(&path) {
        return Err(SkipReason::Protected);
    }
    match path.is_file() {
        true => Ok(path),
        false => Err(SkipReason::FileNotFound),
    }
}

fn describe(entry: &Element, location: &TraktorLocation) -> String {
    let title = entry.attribute("TITLE").unwrap_or(&location.file);
    format!("{title} (Traktor {})", location.key())
}

/// Traktor's metadata for a track. BPM and key are its own analysis.
fn metadata(entry: &Element, path: &std::path::Path) -> TrackMetadata {
    let text = |element: Option<&Element>, key: &str| {
        element
            .and_then(|e| e.attribute(key))
            .filter(|v| !v.is_empty())
            .map(str::to_string)
    };
    let number = |element: Option<&Element>, key: &str| text(element, key)?.parse::<f64>().ok();
    let (album, info, tempo) = (
        entry.child("ALBUM"),
        entry.child("INFO"),
        entry.child("TEMPO"),
    );
    TrackMetadata {
        path: path.to_string_lossy().into_owned(),
        title: text(Some(entry), "TITLE"),
        artist: text(Some(entry), "ARTIST"),
        album: text(album, "TITLE"),
        track_number: number(album, "TRACK").map(|n| n as i32).filter(|n| *n > 0),
        genre: genre_preferring_file(path, text(info, "GENRE")),
        home_genre: Some(text(info, "GENRE").unwrap_or_default()),
        key: text(info, "KEY"),
        year: text(info, "RELEASE_DATE")
            .and_then(|date| date.split('/').next()?.parse().ok())
            .filter(|year: &i32| *year > 0),
        rating: number(info, "RANKING").map(|r| r as i32 / RANKING_PER_STAR),
        play_count: number(info, "PLAYCOUNT").map(|n| n as i32),
        duration_secs: number(info, "PLAYTIME_FLOAT").or_else(|| number(info, "PLAYTIME")),
        bpm: number(tempo, "BPM").filter(|b| *b > 0.0),
        ..Default::default()
    }
}

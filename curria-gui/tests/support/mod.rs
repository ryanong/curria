//! A library of made-up songs, and the app's state on it with a player that
//! makes no sound.

// Each test binary uses its own part of this.
#![allow(dead_code)]

#[cfg(target_os = "macos")]
pub mod window;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::{MATCHING_DIM, VERSION};
use curria::infra::config::Volume;
use curria::{Library, Listener, Progress, UnreadableSong};
use curria_gui::playback::{Engine, OpenError, Output, OutputInUse, Song, SongOpener};
use curria_gui::state::LibraryState;
use curria_gui::workers::{
    EncodeText, Event, GenreWriteWorker, JobWorker, ModelDownloadWorker, PlaybackWorker,
    QueryWorker, UpdateTiming, UpdateWorker,
};

pub const TAG: &str = "LYRICAL";
/// A sound tag that `library_with_near_misses` has saved.
pub const SOUND: &str = "piano";
pub const SONG_SECS: f64 = 300.0;

struct SilentSong;

impl Song for SilentSong {
    fn duration_secs(&self) -> Option<f64> {
        Some(SONG_SECS)
    }

    fn seek(&mut self, _: f64) -> anyhow::Result<()> {
        Ok(())
    }

    fn read(&mut self, out: &mut Vec<f32>) -> anyhow::Result<bool> {
        out.extend([0.0; 200]);
        Ok(true)
    }
}

/// Opens every song but those whose path says they are missing.
struct SilentSongs;

impl SongOpener for SilentSongs {
    fn open(&self, path: &str, _: u32) -> Result<Box<dyn Song>, OpenError> {
        if path.contains("missing") {
            Err(OpenError::Missing)
        } else {
            Ok(Box::new(SilentSong))
        }
    }
}

/// Takes samples and never plays them, so positions stay where they start.
#[derive(Default)]
struct StoppedOutput {
    queued: usize,
}

impl Output for StoppedOutput {
    fn ensure_ready(&mut self) -> Result<u32, String> {
        Ok(100)
    }

    fn queued_frames(&self) -> usize {
        self.queued
    }

    fn push(&mut self, stereo: &[f32]) {
        self.queued += stereo.len() / 2;
    }

    fn clear(&mut self) {
        self.queued = 0;
    }

    fn set_running(&mut self, _: bool) {}

    fn is_lost(&self) -> bool {
        false
    }

    fn choose(&mut self, _: Option<String>) {}

    fn set_volume(&mut self, _: Volume) {}

    fn playing_through(&self) -> Option<OutputInUse> {
        None
    }
}

/// A library with one example of the tag and these songs, closest to the
/// example first.
pub fn library_of(name: &str, songs: &[&str]) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("curria-gui-teach-{name}-{unique}.db"));
    let library = open(&path);
    let example = add_song(&library, "example", 0.0);
    library
        .labels()
        .assign(example, TAG, Fit::new(5).unwrap())
        .unwrap();
    for (nth, song) in songs.iter().enumerate() {
        add_song(&library, song, 0.1 * (nth + 1) as f32);
    }
    path
}

/// The same library, with the tag suggested for every one of `songs`.
pub fn library_suggesting(name: &str, songs: &[&str]) -> PathBuf {
    let path = library_of(name, songs);
    let library = open(&path);
    for song in songs {
        let track = library
            .catalog()
            .track_id_at(&path_of(song))
            .unwrap()
            .unwrap();
        library.labels().suggest(track, TAG).unwrap();
    }
    path
}

/// The same library, with every one of `songs` answered Yes for the tag.
pub fn library_with_yes(name: &str, songs: &[&str]) -> PathBuf {
    let path = library_of(name, songs);
    let library = open(&path);
    for song in songs {
        let track = library
            .catalog()
            .track_id_at(&path_of(song))
            .unwrap()
            .unwrap();
        library
            .labels()
            .assign(track, TAG, Fit::new(5).unwrap())
            .unwrap();
    }
    path
}

/// The same library, with a saved sound tag that every song just misses:
/// "example" is the closest, then `songs` in their order.
pub fn library_with_near_misses(name: &str, songs: &[&str]) -> PathBuf {
    let path = library_of(name, songs);
    let library = open(&path);
    let mut just_unlike_example = vec![0.0; MATCHING_DIM];
    just_unlike_example[0] = 0.1;
    just_unlike_example[2] = 1.0;
    library
        .sound_tags()
        .save(SOUND, 0.5, &just_unlike_example)
        .unwrap();
    path
}

pub fn open(path: &Path) -> Library {
    Library::open_with(path, Default::default()).unwrap()
}

pub fn state_on(path: &Path) -> (LibraryState, flume::Receiver<Event>) {
    state_encoding(path, dummy_text_encoder)
}

/// The app's state with `load_text_encoder` as the listening model's text half.
pub fn state_encoding(
    path: &Path,
    load_text_encoder: impl Fn() -> anyhow::Result<EncodeText> + Send + 'static,
) -> (LibraryState, flume::Receiver<Event>) {
    let (sender, events) = flume::unbounded();
    let never = UpdateTiming {
        settle: Duration::from_secs(3600),
        idle: Duration::from_secs(3600),
    };
    let state = LibraryState::new(
        QueryWorker::spawn_with(open(path), sender.clone(), load_text_encoder),
        JobWorker::spawn_with(open(path), sender.clone(), |library, progress| {
            library.update().with_listener(HearsNothing).run(progress)
        }),
        UpdateWorker::spawn(open(path), sender.clone(), never),
        GenreWriteWorker::spawn(open(path), sender.clone()),
        PlaybackWorker::spawn_with(sender.clone(), || {
            Engine::new(Box::new(SilentSongs), Box::new(StoppedOutput::default()))
        }),
        ModelDownloadWorker::spawn(sender),
    );
    (state, events)
}

/// Finds no song to listen to, so an update never loads the listening model.
struct HearsNothing;

impl Listener for HearsNothing {
    fn waiting(&self) -> anyhow::Result<BTreeSet<TrackId>> {
        Ok(BTreeSet::new())
    }

    fn listen(&self, _: &dyn Progress) -> anyhow::Result<Vec<UnreadableSong>> {
        Ok(Vec::new())
    }
}

/// Stands in for the listening model's text half, which takes over a gigabyte
/// of memory. Every text is unlike every song.
pub fn dummy_text_encoder() -> anyhow::Result<EncodeText> {
    let mut unlike_every_song = vec![0.0; MATCHING_DIM];
    unlike_every_song[0] = -1.0;
    Ok(Box::new(move |_| Ok(unlike_every_song.clone())))
}

/// Every text sounds like "example", and less like each song after it.
pub fn text_like_example() -> anyhow::Result<EncodeText> {
    let mut like_example = vec![0.0; MATCHING_DIM];
    like_example[0] = 1.0;
    Ok(Box::new(move |_| Ok(like_example.clone())))
}

pub fn path_of(song: &str) -> String {
    format!("/music/{song}.mp3")
}

fn add_song(library: &Library, title: &str, distance: f32) -> TrackId {
    let metadata = TrackMetadata {
        path: path_of(title),
        title: Some(title.to_string()),
        duration_secs: Some(SONG_SECS),
        ..TrackMetadata::default()
    };
    let track = library.catalog().upsert_track(&metadata).unwrap();
    let mut embedding = vec![0.0; 512];
    embedding[0] = 1.0;
    embedding[1] = distance;
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding,
        tagging: Vec::new(),
    };
    library
        .embeddings()
        .write(track, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
        .unwrap();
    track
}

//! Bringing the whole library up to date in one go. Listening is stood in for,
//! so these run without the models.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::Result;
use candle_core::Device;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::muq::MUQ_EMBEDDING_DIM;
use curria::embedding::muq_repository::MuqEmbedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::{MUQ_VERSION, VERSION};
use curria::features::{self, AudioFeatures};
use curria::{
    ClassifyOptions, HomeLocation, Library, LibraryUpdateReport, ListenReport, Listener,
    NoProgress, Progress, TrainOptions, UnreadableReason, UnreadableSong, UpdateProgress,
    UpdateStep,
};

/// Hears every song alike, without opening its file.
struct QuickEar<'a>(&'a Library);

impl Listener for QuickEar<'_> {
    fn waiting(&self) -> Result<BTreeSet<TrackId>> {
        let unheard = self
            .0
            .muq_embeddings()
            .tracks_needing_embeddings(MUQ_VERSION)?;
        Ok(unheard.into_iter().map(|source| source.id).collect())
    }

    fn listen(&self, progress: &dyn Progress) -> Result<Vec<UnreadableSong>> {
        let waiting = self.waiting()?;
        progress.start(waiting.len() as u64);
        for track in waiting {
            if progress.is_cancelled() {
                break;
            }
            hear(self.0, track);
            progress.advance(1);
        }
        Ok(Vec::new())
    }
}

/// Remembers the steps taken, and asks to stop once enough songs are heard.
struct StopAfter {
    songs: usize,
    heard: AtomicUsize,
    steps: Mutex<Vec<UpdateStep>>,
}

impl StopAfter {
    fn songs(songs: usize) -> Self {
        Self {
            songs,
            heard: AtomicUsize::new(0),
            steps: Mutex::default(),
        }
    }

    fn never() -> Self {
        Self::songs(usize::MAX)
    }

    fn steps(&self) -> Vec<UpdateStep> {
        self.steps.lock().unwrap().clone()
    }
}

impl Progress for StopAfter {
    fn advance(&self, songs: u64) {
        self.heard.fetch_add(songs as usize, Ordering::SeqCst);
    }

    fn is_cancelled(&self) -> bool {
        self.heard.load(Ordering::SeqCst) >= self.songs
    }
}

impl UpdateProgress for StopAfter {
    fn step(&self, step: UpdateStep) {
        self.steps.lock().unwrap().push(step);
    }
}

fn hear(library: &Library, track: TrackId) {
    let mut clap = vec![0.0; 512];
    clap[track.0 as usize % 2] = 1.0;
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding: clap,
    };
    library
        .embeddings()
        .write(track, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
        .unwrap();
    let muq = MuqEmbedding {
        vector: vec![0.03125; MUQ_EMBEDDING_DIM],
        window_count: 1,
    };
    library
        .muq_embeddings()
        .write(track, &muq, MUQ_VERSION)
        .unwrap();
    library
        .features()
        .upsert(track, &plain_features(), features::VERSION)
        .unwrap();
}

fn plain_features() -> AudioFeatures {
    AudioFeatures {
        analyzed_secs: 300.0,
        tempo_candidates: Vec::new(),
        beat_confidence: 0.0,
        tempo_stability: None,
        onset_rate: 0.0,
        hpss_ratio: 0.5,
        attack_sharpness: 0.0,
        decay_time: None,
        lufs: -20.0,
        crest_factor: 10.0,
        dynamic_range: 5.0,
        key_sequence: Vec::new(),
        key_confidence: 0.0,
        mode: None,
        modulation_count: 0,
        spectral_centroid: 1000.0,
        spectral_rolloff: 3000.0,
        spectral_flatness: 0.1,
        spectral_bandwidth: 1500.0,
        stereo_width: 0.0,
        low_end_energy: 0.2,
        timbre_jitter: 0.05,
    }
}

fn add_song(library: &Library, name: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        title: Some(name.to_string()),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

/// Heard songs tagged STILL and FLOWING, learned from and suggested for.
fn up_to_date_library() -> Library {
    let library = Library::in_memory().unwrap();
    for i in 0..20 {
        let track = add_song(&library, &format!("tagged {i}"));
        hear(&library, track);
        library
            .catalog()
            .seed(track, ["STILL", "FLOWING"][i % 2])
            .unwrap();
    }
    let options = TrainOptions {
        epochs: 2,
        ..TrainOptions::default()
    };
    library.train().run(&options, &NoProgress).unwrap();
    library
        .classify()
        .run(&ClassifyOptions::default(), &Device::Cpu)
        .unwrap();
    library
}

fn update(library: &Library, progress: &StopAfter) -> LibraryUpdateReport {
    library
        .update()
        .with_listener(QuickEar(library))
        .run(progress)
        .unwrap()
}

/// A folder of playlists with one song in its music folder.
fn home_with_a_song(name: &str) -> HomeLocation {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root: PathBuf = std::env::temp_dir().join(format!("curria-update-{name}-{unique}"));
    for folder in ["Music", "Playlists"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    std::fs::write(root.join("Music/new.mp3"), "").unwrap();
    HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    }
}

#[test]
fn an_update_with_nothing_to_do_takes_no_steps() {
    let library = up_to_date_library();
    let progress = StopAfter::never();

    update(&library, &progress);

    assert_eq!(progress.steps(), []);
}

#[test]
fn new_songs_are_heard_and_judged_without_learning_again() {
    let library = up_to_date_library();
    let model = library.models().latest_id().unwrap().unwrap();
    let new = add_song(&library, "new");
    let progress = StopAfter::never();

    let report = update(&library, &progress);

    assert_eq!(progress.steps(), [UpdateStep::Listen, UpdateStep::Suggest]);
    assert_eq!(
        report.listened,
        Some(ListenReport {
            heard: 1,
            remaining: 0
        })
    );
    let score = library.scores().score(new, "STILL", model).unwrap();
    assert!(score.is_some());
}

#[test]
fn new_songs_in_the_home_are_read_before_they_are_heard() {
    let library = Library::in_memory().unwrap();
    library
        .choose_home()
        .run(&home_with_a_song("read"))
        .unwrap();
    let progress = StopAfter::never();

    let report = update(&library, &progress);

    assert_eq!(progress.steps(), [UpdateStep::ReadHome, UpdateStep::Listen]);
    assert_eq!(report.read.unwrap().added, 1);
    assert_eq!(report.listened.unwrap().heard, 1);
}

#[test]
fn songs_already_in_curria_are_heard_with_no_home_chosen() {
    let library = Library::in_memory().unwrap();
    add_song(&library, "a");

    let report = update(&library, &StopAfter::never());

    assert!(report.read.is_none());
    assert_eq!(report.listened.unwrap().heard, 1);
}

/// The user stops the update as soon as it starts to learn.
#[derive(Default)]
struct StopWhenLearning(AtomicUsize);

impl Progress for StopWhenLearning {
    fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }
}

impl UpdateProgress for StopWhenLearning {
    fn step(&self, step: UpdateStep) {
        if step == UpdateStep::Learn {
            self.0.store(1, Ordering::SeqCst);
        }
    }
}

#[test]
fn stopping_while_learning_from_new_tags_keeps_the_model_in_use() {
    let library = up_to_date_library();
    let before = library.models().latest_id().unwrap();
    library
        .db()
        .conn()
        .execute("UPDATE models SET trained_as_of = '2020-01-01'", [])
        .unwrap();

    let report = library
        .update()
        .with_listener(QuickEar(&library))
        .run(&StopWhenLearning::default())
        .unwrap();

    assert!(report.cancelled);
    assert!(report.learned.is_none());
    assert_eq!(library.models().latest_id().unwrap(), before);
}

#[test]
fn a_stopped_update_keeps_what_it_heard_and_the_next_hears_the_rest() {
    let library = Library::in_memory().unwrap();
    for i in 0..8 {
        add_song(&library, &format!("new {i}"));
    }

    let stopped = update(&library, &StopAfter::songs(3));
    let continued = update(&library, &StopAfter::never());

    assert!(stopped.cancelled);
    assert_eq!(
        stopped.listened,
        Some(ListenReport {
            heard: 3,
            remaining: 5
        })
    );
    assert_eq!(continued.listened.unwrap().heard, 5);
}

#[test]
fn a_library_with_new_tags_is_not_up_to_date() {
    let library = up_to_date_library();
    library
        .db()
        .conn()
        .execute("UPDATE models SET trained_as_of = '2020-01-01'", [])
        .unwrap();

    let standing = library.standing().run().unwrap();

    assert!(standing.learning_is_due);
    assert!(!standing.is_up_to_date());
    assert_eq!(standing.tagged_songs, 20);
}

/// Measures each waiting song for real, which is enough to find a file that
/// cannot be read.
struct MeasuringEar<'a>(&'a Library);

impl Listener for MeasuringEar<'_> {
    fn waiting(&self) -> Result<BTreeSet<TrackId>> {
        let plan = self.0.analyze().plan(false)?;
        Ok(plan.tracks.iter().map(|track| track.source.id).collect())
    }

    fn listen(&self, progress: &dyn Progress) -> Result<Vec<UnreadableSong>> {
        let plan = self.0.analyze().plan(false)?;
        Ok(self.0.analyze().run(&plan, 1, progress)?.unreadable)
    }
}

#[test]
fn songs_that_could_not_be_read_are_listed_with_why() {
    let home = home_with_a_song("unreadable");
    let HomeLocation::PlaylistFiles { playlist_dir, .. } = &home else {
        unreachable!()
    };
    std::fs::write(
        playlist_dir.join("Friday.m3u8"),
        "#EXTM3U\n../Music/new.mp3\n../Music/gone.mp3\n",
    )
    .unwrap();
    let library = Library::in_memory().unwrap();
    library.choose_home().run(&home).unwrap();

    let report = library
        .update()
        .with_listener(MeasuringEar(&library))
        .run(&StopAfter::never())
        .unwrap();

    let reasons: Vec<_> = report
        .unreadable
        .iter()
        .map(|song| {
            (
                song.name.as_str(),
                matches!(song.reason, UnreadableReason::Damaged(_)),
            )
        })
        .collect();
    assert_eq!(reasons, [("gone.mp3", false), ("new.mp3", true)]);
    assert_eq!(report.unreadable[0].reason, UnreadableReason::Missing);
}

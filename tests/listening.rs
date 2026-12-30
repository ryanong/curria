//! Listening: which songs need it, and what the listening model stores for them.

mod support;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::vectors::cosine_similarity;
use curria::embedding::{MATCHING_DIM, TAGGING_DIM, VERSION};
use curria::{Library, ListeningModelMissing, NoProgress, Progress};
use support::{store_mean_embedding, store_mean_embedding_at};

const FIXTURES: [&str; 4] = ["tone.flac", "tone.mp3", "tone_nopns.m4a", "tone_noxing.mp3"];

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            duration_secs: Some(450.0),
            ..Default::default()
        })
        .unwrap()
}

fn planned(library: &Library, reprocess: bool) -> Vec<TrackId> {
    let plan = library.ingest().plan(reprocess).unwrap();
    plan.tracks.iter().map(|track| track.id).collect()
}

// ── Planning ────────────────────────────────────────────────────────────

#[test]
fn only_songs_without_current_embeddings_are_listened_to() {
    let library = Library::in_memory().unwrap();
    let new = add_track(&library, "/music/new.mp3");
    let stale = add_track(&library, "/music/stale.mp3");
    let current = add_track(&library, "/music/current.mp3");
    store_mean_embedding_at(&library, stale, &[1.0; MATCHING_DIM], VERSION - 1);
    store_mean_embedding(&library, current, &[1.0; MATCHING_DIM]);

    assert_eq!(planned(&library, false), vec![new, stale]);
}

#[test]
fn reprocessing_listens_to_every_song_again() {
    let library = Library::in_memory().unwrap();
    let current = add_track(&library, "/music/current.mp3");
    store_mean_embedding(&library, current, &[1.0; MATCHING_DIM]);

    assert_eq!(planned(&library, true), vec![current]);
}

#[test]
fn the_plan_reports_what_an_upgrade_costs() {
    let library = Library::in_memory().unwrap();
    add_track(&library, "/music/new.mp3");
    let stale = add_track(&library, "/music/stale.mp3");
    store_mean_embedding_at(&library, stale, &[1.0; MATCHING_DIM], VERSION - 1);

    let upgrade = library.ingest().plan(false).unwrap().upgrade.unwrap();

    assert_eq!(
        (upgrade.stale_tracks, upgrade.audio_secs, upgrade.windows),
        (1, 450.0, 10)
    );
}

// ── What the tagging embedding must not influence ───────────────────────

#[test]
fn suggested_candidates_ignore_the_tagging_embedding() {
    let library = Library::in_memory().unwrap();
    let store = |name: &str, matching: [f32; 2], tagging: [f32; 2]| {
        let track = add_track(&library, name);
        let window = ChunkEmbedding {
            chunk_index: 0,
            offset_secs: 0.0,
            embedding: matching.to_vec(),
            tagging: tagging.to_vec(),
        };
        library
            .embeddings()
            .write(track, &TrackEmbedding::from_chunks(vec![window]), VERSION)
            .unwrap();
        track
    };
    let tagged = store("/music/tagged.mp3", [1.0, 0.0], [1.0, 0.0]);
    let alike = store("/music/alike.mp3", [0.99, 0.1], [0.0, 1.0]);
    store("/music/unlike.mp3", [0.0, 1.0], [1.0, 0.0]);
    library.labels().seed(tagged, "STILL").unwrap();

    let suggestions = library.suggest_candidates().run("STILL").unwrap();

    assert_eq!(suggestions.candidates[0].0, alike);
}

// ── Listening ───────────────────────────────────────────────────────────

#[derive(Default)]
struct CountingProgress {
    finished_tracks: AtomicUsize,
}

impl Progress for CountingProgress {
    fn advance(&self, _: u64) {
        self.finished_tracks.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn listening_without_the_model_fails_before_any_song() {
    let library = Library::in_memory().unwrap();
    add_track(&library, &fixture("tone.mp3"));
    let missing = PathBuf::from("/nowhere/listening-model");
    let ingest = library.ingest().with_model(missing.clone());
    let plan = ingest.plan(false).unwrap();
    let progress = CountingProgress::default();

    let error = ingest.run(&plan, 1, &progress).unwrap_err();

    assert_eq!(
        error.downcast_ref::<ListeningModelMissing>().unwrap().path,
        missing
    );
    assert_eq!(progress.finished_tracks.load(Ordering::SeqCst), 0);
}

#[test]
#[ignore = "requires the listening model's files"]
fn a_new_song_gets_both_embeddings_for_every_window() {
    let library = library_of_fixtures();
    let song = library.catalog().audio_sources().unwrap()[0].id;

    listen(&library, 1);

    let windows = library.embeddings().chunk_embeddings(song).unwrap();
    let info = library.embeddings().info(song).unwrap().unwrap();
    let mean_tagging = library.embeddings().mean_tagging(song).unwrap().unwrap();
    assert!(!windows.is_empty());
    assert_eq!(info.chunk_count, windows.len());
    assert!(windows.iter().all(|w| w.embedding.len() == MATCHING_DIM));
    assert!(windows.iter().all(|w| w.tagging.len() == TAGGING_DIM));
    assert_eq!(mean_tagging.len(), TAGGING_DIM);
}

#[test]
#[ignore = "requires the listening model's files"]
fn embeddings_agree_across_worker_counts() {
    let serial = library_of_fixtures();
    let concurrent = library_of_fixtures();

    listen(&serial, 1);
    listen(&concurrent, 4);

    let (serial, concurrent) = (every_window(&serial), every_window(&concurrent));
    assert_eq!(serial.len(), concurrent.len());
    for (one, four) in serial.iter().zip(&concurrent) {
        assert_eq!(
            (one.chunk_index, one.offset_secs),
            (four.chunk_index, four.offset_secs)
        );
        assert!(cosine_similarity(&one.embedding, &four.embedding) >= 0.9999);
        assert!(cosine_similarity(&one.tagging, &four.tagging) >= 0.9999);
    }
}

fn library_of_fixtures() -> Library {
    let library = Library::in_memory().unwrap();
    for name in FIXTURES {
        add_track(&library, &fixture(name));
    }
    library
}

fn listen(library: &Library, jobs: usize) {
    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();
    let report = ingest.run(&plan, jobs, &NoProgress).unwrap();
    assert_eq!(report.failed, 0);
}

/// The windows of every song, in the order the songs were added.
fn every_window(library: &Library) -> Vec<ChunkEmbedding> {
    let songs = library.catalog().audio_sources().unwrap();
    songs
        .iter()
        .flat_map(|song| library.embeddings().chunk_embeddings(song.id).unwrap())
        .collect()
}

fn fixture(name: &str) -> String {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/audio");
    directory.join(name).to_string_lossy().into_owned()
}

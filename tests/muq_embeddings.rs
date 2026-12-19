//! MuQ embeddings: how they are stored, planned and ingested beside CLAP's.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use candle_core::Device;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::encoder::cosine_similarity;
use curria::embedding::ingest_tracks::{ComputedEmbeddings, record_embeddings};
use curria::embedding::muq::MUQ_EMBEDDING_DIM;
use curria::embedding::muq_repository::MuqEmbedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::{MUQ_VERSION, VERSION};
use curria::search::{RankMode, SearchFilters};
use curria::{Library, MuqModelMissing, NoProgress, Progress, SearchOutcome};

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

fn store_clap(library: &Library, track_id: TrackId) {
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 1.5,
        embedding: vec![0.1; 512],
    };
    library
        .embeddings()
        .write(track_id, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
        .unwrap();
}

fn muq_embedding() -> MuqEmbedding {
    MuqEmbedding {
        vector: vec![0.03125; MUQ_EMBEDDING_DIM],
        window_count: 10,
    }
}

fn store_muq_at(library: &Library, track_id: TrackId, version: i64) {
    library
        .muq_embeddings()
        .write(track_id, &muq_embedding(), version)
        .unwrap();
}

/// Every stored CLAP byte, chunk rows and track-level rows alike.
fn clap_rows(library: &Library) -> Vec<(i64, Vec<u8>, i64, String)> {
    library
        .db()
        .conn()
        .prepare(
            "SELECT track_id, embedding, analyzer_version, created_at FROM embeddings
             UNION ALL
             SELECT track_id, mean_embedding, analyzer_version, created_at FROM track_embeddings
             ORDER BY 1, 2",
        )
        .unwrap()
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

// ── Storage ─────────────────────────────────────────────────────────────

#[test]
fn a_stored_embedding_is_read_back_at_its_version() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, "/music/a.mp3");

    store_muq_at(&library, track, MUQ_VERSION);

    let stored = library.muq_embeddings().get(track, MUQ_VERSION).unwrap();
    assert_eq!(stored, Some(muq_embedding()));
}

#[test]
fn an_embedding_from_another_version_is_not_returned() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, "/music/a.mp3");

    store_muq_at(&library, track, MUQ_VERSION - 1);

    assert_eq!(
        library.muq_embeddings().get(track, MUQ_VERSION).unwrap(),
        None
    );
}

#[test]
fn tracks_with_a_missing_or_stale_embedding_need_one() {
    let library = Library::in_memory().unwrap();
    let missing = add_track(&library, "/music/missing.mp3");
    let stale = add_track(&library, "/music/stale.mp3");
    let current = add_track(&library, "/music/current.mp3");
    store_muq_at(&library, stale, MUQ_VERSION - 1);
    store_muq_at(&library, current, MUQ_VERSION);

    let needing = library
        .muq_embeddings()
        .tracks_needing_embeddings(MUQ_VERSION)
        .unwrap();

    assert_eq!(
        needing.iter().map(|t| t.id).collect::<Vec<_>>(),
        vec![missing, stale]
    );
}

#[test]
fn opening_a_database_from_before_muq_adds_the_table_and_keeps_clap_rows() {
    let path = temp_path("before-muq.db");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let track = add_track(&library, "/music/a.mp3");
    store_clap(&library, track);
    let before = clap_rows(&library);
    library
        .db()
        .conn()
        .execute_batch("DROP TABLE muq_track_embeddings; DROP TABLE schema_migrations")
        .unwrap();
    drop(library);

    let upgraded = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(clap_rows(&upgraded), before);
    assert_eq!(
        upgraded.muq_embeddings().get(track, MUQ_VERSION).unwrap(),
        None
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn reopening_a_database_keeps_its_muq_embeddings() {
    let path = temp_path("reopen-muq.db");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let track = add_track(&library, "/music/a.mp3");
    store_muq_at(&library, track, MUQ_VERSION);
    drop(library);

    let reopened = Library::open_with(&path, Default::default()).unwrap();

    assert_eq!(
        reopened.muq_embeddings().get(track, MUQ_VERSION).unwrap(),
        Some(muq_embedding())
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn recording_only_a_muq_embedding_leaves_clap_rows_unchanged() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, "/music/a.mp3");
    store_clap(&library, track);
    let before = clap_rows(&library);

    let top_up = ComputedEmbeddings {
        clap: None,
        muq: Some(muq_embedding()),
    };
    record_embeddings(library.db(), track, "hash", &top_up).unwrap();

    assert_eq!(clap_rows(&library), before);
    assert!(
        library
            .muq_embeddings()
            .get(track, MUQ_VERSION)
            .unwrap()
            .is_some()
    );
}

// ── Planning ────────────────────────────────────────────────────────────

/// What a plan would compute, as `(track, needs_clap, needs_muq)`.
fn planned(library: &Library, reprocess: bool) -> Vec<(TrackId, bool, bool)> {
    let plan = library.ingest().plan(reprocess).unwrap();
    plan.tracks
        .iter()
        .map(|t| (t.source.id, t.needs_clap, t.needs_muq))
        .collect()
}

#[test]
fn a_new_track_needs_both_embeddings() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, "/music/new.mp3");

    assert_eq!(planned(&library, false), vec![(track, true, true)]);
}

#[test]
fn a_track_with_only_a_clap_embedding_needs_only_muq() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, "/music/clap-only.mp3");
    store_clap(&library, track);

    assert_eq!(planned(&library, false), vec![(track, false, true)]);
}

#[test]
fn a_track_with_both_embeddings_needs_nothing() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, "/music/complete.mp3");
    store_clap(&library, track);
    store_muq_at(&library, track, MUQ_VERSION);

    assert_eq!(planned(&library, false), vec![]);
}

#[test]
fn reprocess_recomputes_both_embeddings_of_a_complete_track() {
    let library = Library::in_memory().unwrap();
    let track = add_track(&library, "/music/complete.mp3");
    store_clap(&library, track);
    store_muq_at(&library, track, MUQ_VERSION);

    assert_eq!(planned(&library, true), vec![(track, true, true)]);
}

#[test]
fn the_plan_reports_what_topping_up_ingested_tracks_costs() {
    let library = Library::in_memory().unwrap();
    add_track(&library, "/music/new.mp3");
    let ingested = add_track(&library, "/music/clap-only.mp3");
    store_clap(&library, ingested);

    let top_up = library.ingest().plan(false).unwrap().muq_top_up.unwrap();

    // 450 s of audio holds ten windows.
    assert_eq!(
        (top_up.tracks, top_up.audio_secs, top_up.muq_passes),
        (1, 450.0, 10)
    );
}

#[test]
fn a_library_of_new_tracks_reports_no_top_up() {
    let library = Library::in_memory().unwrap();
    add_track(&library, "/music/new.mp3");

    assert!(library.ingest().plan(false).unwrap().muq_top_up.is_none());
}

// ── Ingest ──────────────────────────────────────────────────────────────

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
fn ingest_without_the_model_file_fails_before_any_track() {
    let library = Library::in_memory().unwrap();
    add_track(&library, &fixture("tone.mp3"));
    let missing = PathBuf::from("/nowhere/muq.onnx");
    let ingest = library.ingest().with_muq_model(missing.clone());
    let plan = ingest.plan(false).unwrap();
    let progress = CountingProgress::default();

    let error = ingest.run(&plan, &Device::Cpu, 1, &progress).unwrap_err();

    assert_eq!(
        error.downcast_ref::<MuqModelMissing>().unwrap().path,
        missing
    );
    assert_eq!(progress.finished_tracks.load(Ordering::SeqCst), 0);
}

#[test]
#[ignore = "requires the CLAP and MuQ model files"]
fn topping_up_ingested_tracks_leaves_their_clap_rows_byte_identical() {
    let library = library_of_fixtures();
    ingest(&library, 1);
    library
        .db()
        .conn()
        .execute_batch("DELETE FROM muq_track_embeddings")
        .unwrap();
    let before = clap_rows(&library);

    ingest(&library, 1);

    assert_eq!(clap_rows(&library), before);
    assert_eq!(muq_vectors(&library).len(), FIXTURES.len());
}

#[test]
#[ignore = "requires the CLAP and MuQ model files"]
fn muq_embeddings_agree_across_worker_counts() {
    let serial = library_of_fixtures();
    let concurrent = library_of_fixtures();

    ingest(&serial, 1);
    ingest(&concurrent, 4);

    let lowest = muq_vectors(&serial)
        .iter()
        .zip(&muq_vectors(&concurrent))
        .map(|(a, b)| cosine_similarity(a, b))
        .fold(f32::INFINITY, f32::min);
    assert!(lowest >= 0.9999, "lowest cosine similarity {lowest}");
}

// ── What MuQ must not influence ─────────────────────────────────────────

/// Three tracks where CLAP says the first two are alike, with no MuQ yet.
fn library_where_clap_pairs_the_first_two() -> (Library, [TrackId; 3]) {
    let library = Library::in_memory().unwrap();
    let tracks = ["/music/a.mp3", "/music/b.mp3", "/music/c.mp3"].map(|p| add_track(&library, p));
    for (track, direction) in tracks.iter().zip([[1.0, 0.0], [0.99, 0.1], [0.0, 1.0]]) {
        let embedding = padded(&direction, 512);
        let chunk = ChunkEmbedding {
            chunk_index: 0,
            offset_secs: 0.0,
            embedding,
        };
        library
            .embeddings()
            .write(*track, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
            .unwrap();
    }
    (library, tracks)
}

/// Give the tracks MuQ embeddings that say the opposite: the last two alike.
fn add_contradicting_muq(library: &Library, tracks: &[TrackId; 3]) {
    for (track, direction) in tracks.iter().zip([[1.0, 0.0], [0.0, 1.0], [0.0, 1.0]]) {
        let embedding = MuqEmbedding {
            vector: padded(&direction, MUQ_EMBEDDING_DIM),
            window_count: 1,
        };
        library
            .muq_embeddings()
            .write(*track, &embedding, MUQ_VERSION)
            .unwrap();
    }
}

fn padded(values: &[f32], length: usize) -> Vec<f32> {
    let mut vector = values.to_vec();
    vector.resize(length, 0.0);
    vector
}

#[test]
fn duplicates_are_the_same_with_and_without_muq_embeddings() {
    let (library, tracks) = library_where_clap_pairs_the_first_two();
    let duplicates = || {
        let groups = library.find_duplicates().run(0.97).unwrap().groups;
        groups
            .into_iter()
            .map(|group| group.track_ids)
            .collect::<Vec<_>>()
    };
    let without_muq = duplicates();

    add_contradicting_muq(&library, &tracks);

    assert_eq!(duplicates(), without_muq);
    assert_eq!(without_muq, vec![vec![tracks[0], tracks[1]]]);
}

#[test]
fn suggested_candidates_are_the_same_with_and_without_muq_embeddings() {
    let (library, tracks) = library_where_clap_pairs_the_first_two();
    library.catalog().seed(tracks[0], "STILL").unwrap();
    let candidates = || {
        library
            .suggest_candidates()
            .run("STILL")
            .unwrap()
            .candidates
    };
    let without_muq = candidates();

    add_contradicting_muq(&library, &tracks);

    assert_eq!(candidates(), without_muq);
    assert_eq!(without_muq[0].0, tracks[1]);
}

#[test]
#[ignore = "requires the CLAP text model"]
fn search_results_are_the_same_with_and_without_muq_embeddings() {
    let (library, tracks) = library_where_clap_pairs_the_first_two();
    let search = |mode| {
        let report = library
            .search()
            .run("slow piano", 3, &SearchFilters::default(), mode)
            .unwrap();
        match report.outcome {
            SearchOutcome::Ranked(hits) => hits
                .into_iter()
                .map(|hit| (hit.result.track.id(), hit.result.score, hit.homogeneity))
                .collect::<Vec<_>>(),
            SearchOutcome::NoEmbeddings => panic!("every track has a CLAP embedding"),
        }
    };
    let without_muq = (search(RankMode::MeanPool), search(RankMode::MaxPool));

    add_contradicting_muq(&library, &tracks);

    assert_eq!(
        (search(RankMode::MeanPool), search(RankMode::MaxPool)),
        without_muq
    );
}

const FIXTURES: [&str; 4] = ["tone.flac", "tone.mp3", "tone_nopns.m4a", "tone_noxing.mp3"];

fn library_of_fixtures() -> Library {
    let library = Library::in_memory().unwrap();
    for name in FIXTURES {
        add_track(&library, &fixture(name));
    }
    library
}

fn ingest(library: &Library, jobs: usize) {
    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();
    let report = ingest.run(&plan, &Device::Cpu, jobs, &NoProgress).unwrap();
    assert_eq!(report.failed, 0);
}

fn muq_vectors(library: &Library) -> Vec<Vec<f32>> {
    library
        .catalog()
        .audio_sources()
        .unwrap()
        .iter()
        .filter_map(|t| library.muq_embeddings().get(t.id, MUQ_VERSION).unwrap())
        .map(|embedding| embedding.vector)
        .collect()
}

fn fixture(name: &str) -> String {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/audio");
    directory.join(name).to_string_lossy().into_owned()
}

fn temp_path(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("curria-test-{unique}-{name}"))
}

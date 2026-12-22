//! The worker layer, driven without any UI.

use std::path::{Path, PathBuf};
use std::time::Duration;

use curria::catalog::{Fit, TrackId, TrackMetadata};
use curria::embedding::muq::MUQ_EMBEDDING_DIM;
use curria::embedding::muq_repository::MuqEmbedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::{MUQ_VERSION, VERSION};
use curria::features::{self, AudioFeatures};
use curria::{Check, Library, TrackOrder};
use curria_gui::workers::{
    CancelFlag, Event, JobCommand, JobId, JobKind, JobWorker, QueryCommand, QueryWorker, RequestId,
    UpdateSignal, UpdateTiming, UpdateWorker,
};

fn library_with_track(path: &str) -> Library {
    let library = Library::in_memory().unwrap();
    let metadata = TrackMetadata {
        path: path.to_string(),
        ..TrackMetadata::default()
    };
    library.catalog().upsert_track(&metadata).unwrap();
    library
}

/// The next event a worker sends, failing the test rather than hanging.
fn next_event(events: &flume::Receiver<Event>) -> Event {
    events
        .recv_timeout(Duration::from_secs(10))
        .expect("no event from the worker")
}

/// The event that ends a job, skipping its progress reports.
fn job_outcome(events: &flume::Receiver<Event>) -> Event {
    loop {
        match next_event(events) {
            Event::JobProgress { .. } => continue,
            outcome => return outcome,
        }
    }
}

#[test]
fn a_label_command_persists_the_label() {
    let (sender, events) = flume::unbounded();
    let worker = QueryWorker::spawn(library_with_track("/music/a.mp3"), sender);

    worker.send(QueryCommand::Label {
        request: RequestId(1),
        path: "/music/a.mp3".into(),
        label: "house".into(),
        fit: Some(4),
    });
    next_event(&events);
    worker.send(QueryCommand::ListTracks {
        request: RequestId(2),
        label: None,
        order: TrackOrder::Id,
    });

    let Event::Tracks { tracks, .. } = next_event(&events) else {
        panic!("expected tracks")
    };
    let labels: Vec<_> = tracks[0]
        .labels
        .iter()
        .map(|label| label.name.as_str())
        .collect();
    assert_eq!(labels, vec!["house"]);
}

#[test]
fn a_failed_query_is_reported_and_the_worker_keeps_serving() {
    let (sender, events) = flume::unbounded();
    let worker = QueryWorker::spawn(library_with_track("/music/a.mp3"), sender);

    worker.send(QueryCommand::Label {
        request: RequestId(1),
        path: "/music/missing.mp3".into(),
        label: "house".into(),
        fit: None,
    });
    worker.send(QueryCommand::ListTracks {
        request: RequestId(2),
        label: None,
        order: TrackOrder::Id,
    });

    assert!(matches!(
        next_event(&events),
        Event::Error {
            request: RequestId(1),
            ..
        }
    ));
    assert!(matches!(
        next_event(&events),
        Event::Tracks {
            request: RequestId(2),
            ..
        }
    ));
}

#[test]
fn a_cancelled_job_reports_cancelled() {
    let (sender, events) = flume::unbounded();
    let worker = JobWorker::spawn(library_with_track("/music/a.mp3"), sender);
    let cancel = CancelFlag::default();
    cancel.cancel();

    worker.send(JobCommand {
        job: JobId(7),
        kind: JobKind::Update,
        cancel,
    });

    assert!(matches!(
        job_outcome(&events),
        Event::JobCancelled { job: JobId(7) }
    ));
}

#[test]
fn a_failed_job_is_reported_and_the_worker_takes_the_next_job() {
    let (sender, events) = flume::unbounded();
    let worker = JobWorker::spawn(Library::in_memory().unwrap(), sender);

    worker.send(JobCommand {
        job: JobId(1),
        kind: JobKind::Sync,
        cancel: CancelFlag::default(),
    });
    worker.send(JobCommand {
        job: JobId(2),
        kind: JobKind::Update,
        cancel: CancelFlag::default(),
    });

    assert!(matches!(
        job_outcome(&events),
        Event::JobFailed { job: JobId(1), .. }
    ));
    assert!(matches!(
        job_outcome(&events),
        Event::JobFinished { job: JobId(2), .. }
    ));
}

// ── Updates that follow the ratings ─────────────────────────────────────

const SETTLE: Duration = Duration::from_millis(100);
const NEVER: Duration = Duration::from_secs(3600);

fn open(path: &Path) -> Library {
    Library::open_with(path, Default::default()).unwrap()
}

/// A library file of songs tagged STILL and FLOWING, ready to train on.
fn tagged_library(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("curria-gui-{name}-{unique}.db"));
    let library = open(&path);
    for i in 0..20 {
        let track = add_complete_song(&library, &format!("song {i}"), i % 2);
        library
            .catalog()
            .seed(track, ["STILL", "FLOWING"][i % 2])
            .unwrap();
    }
    path
}

fn add_complete_song(library: &Library, title: &str, sound: usize) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{title}.mp3"),
        title: Some(title.to_string()),
        ..TrackMetadata::default()
    };
    let track = library.catalog().upsert_track(&metadata).unwrap();
    let mut clap = vec![0.0; 512];
    clap[sound] = 1.0;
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
    track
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

fn update_worker(path: &Path, idle: Duration) -> (UpdateWorker, flume::Receiver<Event>) {
    let (sender, events) = flume::unbounded();
    let timing = UpdateTiming {
        settle: SETTLE,
        idle,
    };
    (UpdateWorker::spawn(open(path), sender, timing), events)
}

fn update_outcome(events: &flume::Receiver<Event>) -> Event {
    events
        .recv_timeout(Duration::from_secs(60))
        .expect("the update did not end")
}

#[test]
fn several_quick_ratings_cause_one_update() {
    let path = tagged_library("several-ratings");
    let (worker, events) = update_worker(&path, NEVER);

    for _ in 0..3 {
        worker.send(UpdateSignal::Rated);
    }

    assert!(matches!(
        next_event(&events),
        Event::Updating {
            check: Check::Quick
        }
    ));
    assert!(matches!(update_outcome(&events), Event::Updated { .. }));
    assert!(
        events.recv_timeout(5 * SETTLE).is_err(),
        "a second update started"
    );
}

#[test]
fn a_rating_during_an_update_restarts_it_with_that_rating() {
    let path = tagged_library("rating-during-update");
    let library = open(&path);
    let (worker, events) = update_worker(&path, NEVER);
    worker.send(UpdateSignal::Rated);
    assert!(matches!(next_event(&events), Event::Updating { .. }));

    let late = add_complete_song(&library, "late", 0);
    library
        .catalog()
        .assign(late, "STILL", Fit::new(5).unwrap())
        .unwrap();
    worker.send(UpdateSignal::Rated);

    assert!(matches!(update_outcome(&events), Event::UpdateStopped));
    assert!(matches!(next_event(&events), Event::Updating { .. }));
    let Event::Updated { report } = update_outcome(&events) else {
        panic!("expected an update")
    };
    assert_eq!(report.trained.trained_on, 21);
}

#[test]
fn a_failed_update_is_reported_and_leaves_the_previous_model_in_use() {
    let path = tagged_library("failed-update");
    let library = open(&path);
    let (worker, events) = update_worker(&path, NEVER);
    worker.send(UpdateSignal::Rated);
    next_event(&events);
    let Event::Updated { report } = update_outcome(&events) else {
        panic!("expected an update")
    };

    let metadata = TrackMetadata {
        path: "/music/not-ingested.mp3".into(),
        ..TrackMetadata::default()
    };
    let not_ingested = library.catalog().upsert_track(&metadata).unwrap();
    library
        .catalog()
        .assign(not_ingested, "STILL", Fit::new(5).unwrap())
        .unwrap();
    worker.send(UpdateSignal::Rated);

    assert!(matches!(next_event(&events), Event::Updating { .. }));
    assert!(matches!(
        update_outcome(&events),
        Event::UpdateFailed { .. }
    ));
    assert_eq!(
        library.models().latest_id().unwrap(),
        Some(report.trained.model_id)
    );
    assert_eq!(
        library.catalog().labels_for(not_ingested).unwrap()[0].fit,
        Some(Fit::new(5).unwrap())
    );
}

#[test]
fn an_idle_full_check_stops_when_the_user_returns() {
    let path = tagged_library("idle-check");
    let (worker, events) = update_worker(&path, SETTLE);
    assert!(matches!(
        next_event(&events),
        Event::Updating { check: Check::Full }
    ));

    worker.send(UpdateSignal::Active);

    assert!(matches!(update_outcome(&events), Event::UpdateStopped));
    assert_eq!(open(&path).models().latest_id().unwrap(), None);
}

#[test]
fn no_idle_check_runs_when_nothing_was_rated_since_the_last() {
    let path = tagged_library("nothing-new");
    let options = curria::TrainOptions {
        epochs: 1,
        ..Default::default()
    };
    open(&path)
        .train()
        .run(&options, &curria::NoProgress)
        .unwrap();

    let (_worker, events) = update_worker(&path, SETTLE);

    assert!(
        events.recv_timeout(5 * SETTLE).is_err(),
        "an idle check started"
    );
}

#[test]
fn an_answer_to_a_suggestion_can_be_undone_and_the_question_is_asked_again() {
    let (sender, events) = flume::unbounded();
    let library = library_with_track("/music/a.mp3");
    let track = library
        .catalog()
        .track_id_at("/music/a.mp3")
        .unwrap()
        .unwrap();
    library.catalog().suggest(track, "STILL").unwrap();
    let worker = QueryWorker::spawn(library, sender);

    worker.send(QueryCommand::Label {
        request: RequestId(1),
        path: "/music/a.mp3".into(),
        label: "STILL".into(),
        fit: Some(3),
    });
    next_event(&events);
    worker.send(QueryCommand::UndoRating {
        request: RequestId(2),
        track,
        label: "STILL".into(),
    });
    assert!(matches!(next_event(&events), Event::RatingUndone { .. }));
    worker.send(QueryCommand::ListTracks {
        request: RequestId(3),
        label: None,
        order: TrackOrder::Id,
    });

    let Event::Tracks { tracks, .. } = next_event(&events) else {
        panic!("expected tracks")
    };
    let row = curria_gui::state::TrackRow::of(&tracks[0]);
    assert!(row.tags.is_empty());
    assert_eq!(
        row.suggestion.map(|suggestion| suggestion.tag),
        Some("STILL".into())
    );
}

#[test]
fn tags_are_listed_in_the_order_they_were_created() {
    let (sender, events) = flume::unbounded();
    let worker = QueryWorker::spawn(library_with_track("/music/a.mp3"), sender);
    for (request, label) in [(1, "STILL"), (2, "FLOWING")] {
        worker.send(QueryCommand::Label {
            request: RequestId(request),
            path: "/music/a.mp3".into(),
            label: label.into(),
            fit: None,
        });
        next_event(&events);
    }

    worker.send(QueryCommand::ListTags {
        request: RequestId(3),
    });

    let Event::Tags { tags, .. } = next_event(&events) else {
        panic!("expected tags")
    };
    assert_eq!(tags, vec!["STILL", "FLOWING"]);
}

/// A library file of two songs, in a folder of its own so its backups are too.
fn library_file_of_two_songs() -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir()
        .join(format!("curria-gui-upkeep-{unique}"))
        .join("library.db");
    let library = open(&path);
    for title in ["first", "second"] {
        let metadata = TrackMetadata {
            path: format!("/music/{title}.mp3"),
            ..TrackMetadata::default()
        };
        library.catalog().upsert_track(&metadata).unwrap();
    }
    path
}

fn run_job(worker: &JobWorker, events: &flume::Receiver<Event>, kind: JobKind) -> Event {
    worker.send(JobCommand {
        job: JobId(1),
        kind,
        cancel: CancelFlag::default(),
    });
    job_outcome(events)
}

fn song_count(library: &Library) -> usize {
    let count: i64 = library
        .db()
        .conn()
        .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
        .unwrap();
    count as usize
}

#[test]
fn a_restore_job_puts_a_backup_back_while_other_workers_keep_the_library_open() {
    let path = library_file_of_two_songs();
    let (sender, events) = flume::unbounded();
    let worker = JobWorker::spawn(open(&path), sender);
    let reader = open(&path);
    let Event::JobFinished {
        report: curria_gui::workers::JobReport::BackedUp(two_songs),
        ..
    } = run_job(&worker, &events, JobKind::BackUp)
    else {
        panic!("the backup failed");
    };
    run_job(&worker, &events, JobKind::DeleteLibrary);
    assert_eq!(song_count(&reader), 0);

    run_job(&worker, &events, JobKind::Restore(two_songs));

    assert_eq!(song_count(&reader), 2);
}

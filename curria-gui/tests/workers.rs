//! The worker layer, driven without any UI.

use std::time::Duration;

use curria::catalog::TrackMetadata;
use curria::{HomeLocation, Library, TrackOrder};
use curria_gui::workers::{
    CancelFlag, Event, JobCommand, JobId, JobKind, JobWorker, QueryCommand, QueryWorker, RequestId,
};

fn library_with_track(path: &str) -> Library {
    let library = Library::in_memory().unwrap();
    let metadata = TrackMetadata { path: path.to_string(), ..TrackMetadata::default() };
    library.catalog().upsert_track(&metadata).unwrap();
    library
}

/// The next event a worker sends, failing the test rather than hanging.
fn next_event(events: &flume::Receiver<Event>) -> Event {
    events.recv_timeout(Duration::from_secs(10)).expect("no event from the worker")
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
    worker.send(QueryCommand::ListTracks { request: RequestId(2), label: None, order: TrackOrder::Id });

    let Event::Tracks { tracks, .. } = next_event(&events) else { panic!("expected tracks") };
    let labels: Vec<_> = tracks[0].labels.iter().map(|label| label.name.as_str()).collect();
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
    worker.send(QueryCommand::ListTracks { request: RequestId(2), label: None, order: TrackOrder::Id });

    assert!(matches!(next_event(&events), Event::Error { request: RequestId(1), .. }));
    assert!(matches!(next_event(&events), Event::Tracks { request: RequestId(2), .. }));
}

#[test]
fn a_cancelled_job_reports_cancelled() {
    let (sender, events) = flume::unbounded();
    let worker = JobWorker::spawn(library_with_track("/music/a.mp3"), sender);
    let cancel = CancelFlag::default();
    cancel.cancel();

    worker.send(JobCommand { job: JobId(7), kind: JobKind::Analyze { reprocess: false }, cancel });

    assert!(matches!(job_outcome(&events), Event::JobCancelled { job: JobId(7) }));
}

#[test]
fn a_failed_job_is_reported_and_the_worker_takes_the_next_job() {
    let (sender, events) = flume::unbounded();
    let worker = JobWorker::spawn(Library::in_memory().unwrap(), sender);

    worker.send(JobCommand { job: JobId(1), kind: JobKind::Train, cancel: CancelFlag::default() });
    worker.send(JobCommand {
        job: JobId(2),
        kind: JobKind::Analyze { reprocess: false },
        cancel: CancelFlag::default(),
    });

    assert!(matches!(job_outcome(&events), Event::JobFailed { job: JobId(1), .. }));
    assert!(matches!(job_outcome(&events), Event::JobFinished { job: JobId(2), .. }));
}

#[test]
fn a_create_playlist_command_adds_an_empty_playlist_to_the_home() {
    let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("curria-gui-home-{unique}"));
    let playlist_dir = root.join("Playlists");
    std::fs::create_dir_all(&playlist_dir).unwrap();
    std::fs::create_dir_all(root.join("Music")).unwrap();
    let library = Library::in_memory().unwrap();
    let home = HomeLocation::PlaylistFiles { music_dir: root.join("Music"), playlist_dir: playlist_dir.clone() };
    library.choose_home().run(&home).unwrap();
    let (sender, events) = flume::unbounded();
    let worker = QueryWorker::spawn(library, sender);

    worker.send(QueryCommand::CreatePlaylist { request: RequestId(1), name: "Warm-up".into() });

    let Event::PlaylistCreated { .. } = next_event(&events) else { panic!("expected the playlist to be created") };
    assert!(playlist_dir.join("Warm-up.m3u8").exists());
}

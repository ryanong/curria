//! Withdrawing a label's positives, and noticing labels changed since training.

mod support;

use curria::Library;
use curria::catalog::{Provenance, TrackId, TrackMetadata};
use support::{fit, test_library};

fn track(library: &Library, path: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: path.to_string(),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

fn set_event_times(library: &Library, at: &str) {
    library
        .db()
        .conn()
        .execute("UPDATE label_events SET at = ?1", [at])
        .unwrap();
}

#[test]
fn withdrawing_a_positive_keeps_the_row_without_a_fit() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.labels().assign(id, "flow", fit(5)).unwrap();

    library.labels().withdraw_positive(id, "flow").unwrap();

    let labels = library.labels().labels_for(id).unwrap();
    assert_eq!(labels.len(), 1);
    assert_eq!(
        (labels[0].provenance, labels[0].fit),
        (Provenance::Assigned, None)
    );
}

#[test]
fn withdrawing_leaves_a_negative_fit_alone() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.labels().assign(id, "flow", fit(1)).unwrap();

    let withdrawn = library.labels().withdraw_positive(id, "flow").unwrap();

    assert!(!withdrawn);
    assert_eq!(
        library.labels().labels_for(id).unwrap()[0].fit,
        Some(fit(1))
    );
}

#[test]
fn a_withdrawn_positive_no_longer_trains() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.labels().seed(id, "flow").unwrap();

    library.labels().withdraw_positive(id, "flow").unwrap();

    assert!(library.labels().training_set(None).unwrap().is_empty());
}

#[test]
fn training_as_of_before_a_withdrawal_still_includes_the_positive() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.labels().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");
    library.labels().withdraw_positive(id, "flow").unwrap();

    let before = library.labels().normalize_time("2026-03-01").unwrap();
    let set = library.labels().training_set(Some(&before)).unwrap();

    assert_eq!(set[0].1.positives, vec!["flow".to_string()]);
}

#[test]
fn training_as_of_after_a_withdrawal_excludes_the_positive() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.labels().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");
    library.labels().withdraw_positive(id, "flow").unwrap();

    let later = library.labels().now().unwrap();
    let set = library.labels().training_set(Some(&later)).unwrap();

    assert!(set.is_empty());
}

#[test]
fn a_label_whose_playlist_changed_after_training_is_flagged() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.labels().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");
    library.labels().withdraw_positive(id, "flow").unwrap();

    let changed = library
        .labels()
        .labels_changed_since("2026-02-01 00:00:00")
        .unwrap();

    assert_eq!(changed, vec!["flow".to_string()]);
}

#[test]
fn a_label_unchanged_since_training_is_not_flagged() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.labels().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");

    let changed = library
        .labels()
        .labels_changed_since("2026-02-01 00:00:00")
        .unwrap();

    assert!(changed.is_empty());
}

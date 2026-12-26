//! Rating labels and taking ratings back, and the training set they make.

mod support;

use curria::Library;
use curria::catalog::{Example, Fit, LabelExamples, Provenance};
use support::{fit, labels_of, row, sample_metadata, temp_db_path, test_library};

/// Move every event recorded so far to `at`, standing in for time passing.
fn backdate_events(library: &Library, at: &str) {
    library
        .db()
        .conn()
        .execute("UPDATE label_events SET at = ?1", [at])
        .unwrap();
}

#[test]
fn a_seeded_label_starts_at_fit_4_unreviewed() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();

    library.catalog().seed(id, "house").unwrap();

    let labels = library.catalog().labels_for(id).unwrap();
    assert_eq!(labels.len(), 1);
    assert_eq!(labels[0].provenance, Provenance::Original);
    assert_eq!(labels[0].fit, Some(Fit::SEED));
    assert!(!labels[0].reviewed);
}

#[test]
fn reseeding_never_overwrites_a_rated_label() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    library.catalog().seed(id, "LYRICAL").unwrap();
    library.catalog().rate(id, "LYRICAL", fit(2)).unwrap();

    let created = library.catalog().seed(id, "LYRICAL").unwrap();

    assert!(!created);
    assert_eq!(
        labels_of(&library, id),
        vec![row("LYRICAL", Provenance::Original, Some(2))]
    );
}

#[test]
fn an_assigned_label_defaults_to_fit_5() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/still.mp3"))
        .unwrap();

    library
        .label_track()
        .run("/music/still.mp3", "STILL", None)
        .unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("STILL", Provenance::Assigned, Some(5))]
    );
}

#[test]
fn assigning_a_suggested_label_keeps_its_provenance() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "LYRICAL").unwrap();

    library.catalog().assign(id, "LYRICAL", fit(5)).unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("LYRICAL", Provenance::Suggested, Some(5))]
    );
}

#[test]
fn a_fit_outside_1_to_5_is_rejected() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();

    let result = library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(6));

    assert!(result.is_err());
    assert!(labels_of(&library, id).is_empty());
}

#[test]
fn confirming_an_unchanged_fit_counts_as_a_review() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "house").unwrap();

    library.catalog().rate(id, "house", fit(4)).unwrap();

    let labels = library.catalog().labels_for(id).unwrap();
    assert_eq!(labels[0].fit, Some(fit(4)));
    assert!(labels[0].reviewed);
}

#[test]
fn rating_a_label_the_track_does_not_have_is_an_error() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();

    assert!(library.catalog().rate(id, "house", fit(5)).is_err());
}

#[test]
fn training_set_reads_fits_as_positives_partly_and_negatives() {
    let library = test_library();
    let liked = library
        .catalog()
        .upsert_track(&sample_metadata("/music/liked.mp3"))
        .unwrap();
    let rejected = library
        .catalog()
        .upsert_track(&sample_metadata("/music/rejected.mp3"))
        .unwrap();
    let partly = library
        .catalog()
        .upsert_track(&sample_metadata("/music/partly.mp3"))
        .unwrap();
    library.catalog().assign(liked, "LYRICAL", fit(4)).unwrap();
    library
        .catalog()
        .assign(rejected, "LYRICAL", fit(1))
        .unwrap();
    library.catalog().assign(partly, "LYRICAL", fit(3)).unwrap();

    let set = library.catalog().training_set(None).unwrap();

    let examples: Vec<_> = set.iter().map(|(s, e)| (s.id, e.clone())).collect();
    assert_eq!(
        examples,
        vec![
            (
                liked,
                LabelExamples {
                    positives: vec!["LYRICAL".into()],
                    ..Default::default()
                }
            ),
            (
                rejected,
                LabelExamples {
                    negatives: vec!["LYRICAL".into()],
                    ..Default::default()
                }
            ),
            (
                partly,
                LabelExamples {
                    partly: vec!["LYRICAL".into()],
                    ..Default::default()
                }
            ),
        ]
    );
}

#[test]
fn an_unrated_suggestion_does_not_train() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "LYRICAL").unwrap();

    assert!(library.catalog().training_set(None).unwrap().is_empty());
}

#[test]
fn an_unrated_suggestion_beside_a_rated_label_is_not_an_example() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "FLOWING").unwrap();
    library.catalog().suggest(id, "STILL").unwrap();

    let set = library.catalog().training_set(None).unwrap();

    assert_eq!(set[0].1.role_for("FLOWING"), Some(Example::Positive));
    assert_eq!(set[0].1.role_for("STILL"), None);
}

#[test]
fn training_set_as_of_a_time_leaves_out_what_was_unrated_then() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "FLOWING").unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .db()
        .conn()
        .execute(
            "UPDATE track_labels SET created_at = '2026-01-10 00:00:00'",
            [],
        )
        .unwrap();
    backdate_events(&library, "2026-01-10 00:00:00");
    library.catalog().rate(id, "STILL", fit(5)).unwrap();

    let set = library
        .catalog()
        .training_set(Some("2026-03-01 00:00:00"))
        .unwrap();

    assert_eq!(set[0].1.role_for("STILL"), None);
}

#[test]
fn training_set_as_of_a_time_uses_the_fit_held_then() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "LYRICAL").unwrap();
    backdate_events(&library, "2026-01-10 00:00:00");
    library.catalog().rate(id, "LYRICAL", fit(1)).unwrap();

    let as_of = library.catalog().normalize_time("2026-03-01").unwrap();
    let set = library.catalog().training_set(Some(&as_of)).unwrap();

    assert_eq!(set[0].1.positives, vec!["LYRICAL".to_string()]);
}

#[test]
fn normalize_time_rejects_an_unreadable_date() {
    let library = test_library();

    assert!(library.catalog().normalize_time("last tuesday").is_err());
}

#[test]
fn undoing_an_answered_suggestion_makes_it_an_unrated_suggestion_again() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();

    library.undo_rating(id, "STILL").unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("STILL", Provenance::Suggested, None)]
    );
}

#[test]
fn undoing_a_changed_fit_restores_the_earlier_fit() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "STILL").unwrap();
    library.catalog().rate(id, "STILL", fit(4)).unwrap();
    library.catalog().rate(id, "STILL", fit(1)).unwrap();

    library.undo_rating(id, "STILL").unwrap();

    assert_eq!(
        labels_of(&library, id),
        vec![row("STILL", Provenance::Original, Some(4))]
    );
}

#[test]
fn undoing_an_added_tag_removes_it() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "LYRICAL", None)
        .unwrap();

    library.undo_rating(id, "LYRICAL").unwrap();

    assert!(labels_of(&library, id).is_empty());
}

#[test]
fn an_undone_rating_stays_in_the_history_beside_its_withdrawal() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();

    library.undo_rating(id, "STILL").unwrap();

    let fits: Vec<Option<i64>> = library
        .db()
        .conn()
        .prepare("SELECT fit FROM label_events WHERE track_id = ?1 ORDER BY id")
        .unwrap()
        .query_map([id], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(fits, vec![Some(5), None]);
}

#[test]
fn an_undone_rating_does_not_train() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();

    library.undo_rating(id, "STILL").unwrap();

    assert!(library.catalog().training_set(None).unwrap().is_empty());
}

#[test]
fn undoing_when_nothing_was_rated_is_an_error() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().suggest(id, "STILL").unwrap();

    assert!(library.undo_rating(id, "STILL").is_err());
}

#[test]
fn undoing_a_rating_waits_for_another_connection_to_finish_writing() {
    let path = temp_db_path("undo-wait");
    let holder = Library::open_with(&path, Default::default()).unwrap();
    let library = Library::open_with(&path, Default::default()).unwrap();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library
        .label_track()
        .run("/music/track.mp3", "STILL", Some(5))
        .unwrap();
    let held = holder.db().transaction().unwrap();
    holder
        .catalog()
        .upsert_track(&sample_metadata("/music/other.mp3"))
        .unwrap();

    let undoing = std::thread::spawn(move || {
        library.undo_rating(id, "STILL").unwrap();
        labels_of(&library, id)
    });
    std::thread::sleep(std::time::Duration::from_millis(200));
    held.commit().unwrap();

    assert!(undoing.join().unwrap().is_empty());
}

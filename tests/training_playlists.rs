//! Playlists that teach a label, from marking them to the training set.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

mod support;

use curria::Library;
use curria::catalog::home::{HomePlaylistId, HomeTrackId};
use curria::catalog::mark_training_playlist::{ExistingExamples, MarkOutcome};
use curria::catalog::write_to_home::PlaylistWrite;
use std::path::{Path, PathBuf};
use support::fit;
use support::home::{
    catalog_id, fit_of, home_root, library_at_home, mark, members_of, playlist_home, write_file,
};

/// A synced home with tracks `a`..`c` and `flow.m3u8` holding `members`.
fn home_with_flow(name: &str, members: &[&str]) -> (PathBuf, Library) {
    let root = home_root(name);
    for track in ["a", "b", "c"] {
        write_file(&root.join(format!("Music/{track}.mp3")), "");
    }
    set_flow(&root, members);
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    (root, library)
}

fn set_flow(root: &Path, members: &[&str]) {
    let lines: String = members
        .iter()
        .map(|m| format!("../Music/{m}.mp3\n"))
        .collect();
    write_file(&root.join("Playlists/flow.m3u8"), &lines);
}

#[test]
fn marking_a_playlist_links_a_label_named_after_it() {
    let (_, library) = home_with_flow("mark", &["a"]);

    let outcome = mark(&library, "flow.m3u8");

    assert_eq!(
        outcome,
        MarkOutcome::Linked {
            label: "flow".into()
        }
    );
}

#[test]
fn the_next_sync_seeds_members_at_fit_4() {
    let (_, library) = home_with_flow("seed", &["a", "b"]);
    mark(&library, "flow.m3u8");

    let report = library.sync().run().unwrap();

    assert_eq!(
        (
            fit_of(&library, "a.mp3", "flow"),
            fit_of(&library, "b.mp3", "flow")
        ),
        (Some(4), Some(4))
    );
    assert_eq!(report.training[0].joined, 2);
}

#[test]
fn a_folder_cannot_be_a_training_playlist() {
    let (root, library) = home_with_flow("folder", &[]);
    std::fs::create_dir_all(root.join("Playlists/Sets")).unwrap();

    let result = library
        .mark_training_playlist()
        .run(&HomePlaylistId("Sets".into()), None, None);

    assert!(result.unwrap_err().to_string().contains("only playlists"));
}

#[test]
fn a_label_name_already_linked_is_refused() {
    let (root, library) = home_with_flow("collision", &[]);
    write_file(&root.join("Playlists/Sets/flow.m3u8"), "");
    mark(&library, "flow.m3u8");

    let result =
        library
            .mark_training_playlist()
            .run(&HomePlaylistId("Sets/flow.m3u8".into()), None, None);

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("already linked to playlist 'flow.m3u8'")
    );
}

#[test]
fn a_suggestion_added_to_the_playlist_in_the_home_becomes_a_positive() {
    let (root, library) = home_with_flow("raise", &[]);
    mark(&library, "flow.m3u8");
    library
        .catalog()
        .suggest(catalog_id(&library, "a.mp3"), "flow")
        .unwrap();
    set_flow(&root, &["a"]);

    library.sync().run().unwrap();

    assert_eq!(fit_of(&library, "a.mp3", "flow"), Some(4));
}

#[test]
fn a_members_user_rating_is_kept() {
    let (_, library) = home_with_flow("keep-rating", &["a"]);
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();
    library
        .catalog()
        .rate(catalog_id(&library, "a.mp3"), "flow", fit(5))
        .unwrap();

    library.sync().run().unwrap();

    assert_eq!(fit_of(&library, "a.mp3", "flow"), Some(5));
}

#[test]
fn leaving_the_playlist_withdraws_the_positive() {
    let (root, library) = home_with_flow("leave", &["a", "b"]);
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();
    library
        .catalog()
        .rate(catalog_id(&library, "a.mp3"), "flow", fit(5))
        .unwrap();
    set_flow(&root, &["b"]);

    let report = library.sync().run().unwrap();

    assert_eq!(fit_of(&library, "a.mp3", "flow"), None);
    assert_eq!(report.training[0].left, 1);
}

#[test]
fn a_negative_rating_outside_the_playlist_survives_sync() {
    let (_, library) = home_with_flow("negative", &["a"]);
    mark(&library, "flow.m3u8");
    library
        .catalog()
        .assign(catalog_id(&library, "b.mp3"), "flow", fit(1))
        .unwrap();

    library.sync().run().unwrap();

    assert_eq!(fit_of(&library, "b.mp3", "flow"), Some(1));
}

#[test]
fn a_rejected_track_still_in_the_playlist_is_reported_as_a_conflict() {
    let (_, library) = home_with_flow("conflict", &["a"]);
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();
    let a = catalog_id(&library, "a.mp3");
    library.catalog().rate(a, "flow", fit(2)).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(fit_of(&library, "a.mp3", "flow"), Some(2));
    assert_eq!(report.training[0].conflicts, vec![a]);
}

#[test]
fn a_member_deleted_from_the_home_keeps_its_positive_until_it_returns() {
    let (root, library) = home_with_flow("absent-member", &["a"]);
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();
    std::fs::remove_file(root.join("Music/a.mp3")).unwrap();
    library.sync().run().unwrap();
    write_file(&root.join("Music/a.mp3"), "");

    library.sync().run().unwrap();

    assert_eq!(fit_of(&library, "a.mp3", "flow"), Some(4));
}

#[test]
fn unmarking_withdraws_the_memberships_positives() {
    let (_, library) = home_with_flow("unmark", &["a", "b"]);
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();

    let withdrawn = library.unmark_training_playlist().run("flow").unwrap();

    assert_eq!(withdrawn, 2);
    assert!(library.homes().training_playlists().unwrap().is_empty());
}

#[test]
fn a_training_playlist_deleted_from_the_home_is_orphaned() {
    let (root, library) = home_with_flow("orphan", &["a"]);
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();
    std::fs::remove_file(root.join("Playlists/flow.m3u8")).unwrap();

    let report = library.sync().run().unwrap();

    assert!(report.training[0].orphaned);
    assert_eq!(fit_of(&library, "a.mp3", "flow"), None);
}

#[test]
fn linking_a_label_with_examples_outside_the_playlist_asks_first() {
    let (_, library) = home_with_flow("needs-decision", &["a"]);
    let b = catalog_id(&library, "b.mp3");
    library.catalog().seed(b, "flow").unwrap();

    let outcome = mark(&library, "flow.m3u8");

    assert_eq!(
        outcome,
        MarkOutcome::NeedsDecision {
            label: "flow".into(),
            outside: vec![b]
        }
    );
    assert!(library.homes().training_playlists().unwrap().is_empty());
}

#[test]
fn choosing_to_add_existing_examples_writes_them_to_the_playlist() {
    let (root, library) = home_with_flow("decide-add", &["a"]);
    library
        .catalog()
        .seed(catalog_id(&library, "b.mp3"), "flow")
        .unwrap();

    library
        .mark_training_playlist()
        .run(
            &HomePlaylistId("flow.m3u8".into()),
            None,
            Some(ExistingExamples::AddToPlaylist),
        )
        .unwrap();

    assert_eq!(
        members_of(&playlist_home(&root), "flow.m3u8"),
        vec!["a.mp3", "b.mp3"]
    );
}

#[test]
fn choosing_to_withdraw_existing_examples_removes_their_positives() {
    let (_, library) = home_with_flow("decide-withdraw", &["a"]);
    library
        .catalog()
        .seed(catalog_id(&library, "b.mp3"), "flow")
        .unwrap();

    library
        .mark_training_playlist()
        .run(
            &HomePlaylistId("flow.m3u8".into()),
            None,
            Some(ExistingExamples::Withdraw),
        )
        .unwrap();

    assert_eq!(fit_of(&library, "b.mp3", "flow"), None);
}

#[test]
fn home_playlists_are_listed_by_their_path_of_names() {
    let root = home_root("list-paths");
    write_file(&root.join("Playlists/Sets/Friday.m3u8"), "");
    let library = library_at_home(&root);

    let paths: Vec<_> = library
        .list_home_playlists()
        .run()
        .unwrap()
        .into_iter()
        .map(|e| e.path)
        .collect();

    assert_eq!(paths, vec!["Sets", "Sets/Friday"]);
}

#[test]
fn a_training_playlist_is_listed_with_its_label() {
    let (_, library) = home_with_flow("list-label", &["a"]);
    library
        .mark_training_playlist()
        .run(&HomePlaylistId("flow.m3u8".into()), Some("FLOWING"), None)
        .unwrap();

    let flow = library.list_home_playlists().find("flow").unwrap();

    assert_eq!(flow.training_label.as_deref(), Some("FLOWING"));
}

#[test]
fn folder_buckets_become_one_playlist_per_label_folder() {
    let root = home_root("buckets");
    write_file(&root.join("Music/bucketed/flow/a.mp3"), "");
    write_file(&root.join("Music/bucketed/flow/deep/b.mp3"), "");
    write_file(&root.join("Music/bucketed/chaos/c.mp3"), "");
    let library = library_at_home(&root);

    library
        .playlists_from_folders()
        .run(&root.join("Music/bucketed"))
        .unwrap();

    let home = playlist_home(&root);
    assert_eq!(
        members_of(&home, "flow.m3u8"),
        vec!["bucketed/flow/a.mp3", "bucketed/flow/deep/b.mp3"]
    );
    assert_eq!(
        members_of(&home, "chaos.m3u8"),
        vec!["bucketed/chaos/c.mp3"]
    );
}

#[test]
fn folder_buckets_outside_the_music_directory_are_refused() {
    let root = home_root("buckets-outside");
    write_file(&root.join("Elsewhere/flow/a.mp3"), "");
    let library = library_at_home(&root);

    let result = library
        .playlists_from_folders()
        .run(&root.join("Elsewhere"));

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("outside the home's music directory")
    );
}

#[test]
fn a_playlist_file_home_drives_the_training_set_from_its_playlists() {
    let (root, library) = home_with_flow("end-to-end", &["a", "b"]);
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();
    set_flow(&root, &["b"]);
    library.sync().run().unwrap();

    library
        .write_to_home()
        .run(&[PlaylistWrite::AddTrack {
            playlist: HomePlaylistId("flow.m3u8".into()),
            track: HomeTrackId("c.mp3".into()),
        }])
        .unwrap();
    library.sync().run().unwrap();

    let positives: Vec<_> = library
        .catalog()
        .training_set(None)
        .unwrap()
        .into_iter()
        .filter(|(_, examples)| examples.positives.contains(&"flow".to_string()))
        .map(|(source, _)| source.id)
        .collect();
    assert_eq!(
        positives,
        vec![catalog_id(&library, "b.mp3"), catalog_id(&library, "c.mp3")]
    );
}

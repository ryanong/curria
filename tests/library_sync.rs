//! Syncing the library with its home.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

mod support;

use curria::catalog::home::{HomeLocation, SkipReason};
use curria::catalog::{Fit, TrackId};
use std::path::Path;
use support::home::{
    catalog_id, fit_of, home_root, library_at_home, mark, playlist_location, write_file,
};
use support::{fit, test_library};

/// An audio file at `path` whose genre tag is `genre`.
fn song_with_genre(path: &Path, genre: &str) {
    use lofty::config::WriteOptions;
    use lofty::file::{AudioFile, TaggedFileExt};
    use lofty::tag::Accessor;
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::copy("tests/fixtures/audio/tone.mp3", path).unwrap();
    let mut tagged = lofty::read_from_path(path).unwrap();
    tagged.primary_tag_mut().unwrap().set_genre(genre.into());
    tagged.save_to_path(path, WriteOptions::default()).unwrap();
}

#[test]
fn sync_without_a_home_fails_and_changes_nothing() {
    let library = test_library();

    let result = library.sync().run();

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("No home library yet")
    );
    assert!(library.catalog().tracks().unwrap().is_empty());
}

#[test]
fn choosing_a_home_that_does_not_exist_is_refused() {
    let library = test_library();
    let root = home_root("no-such-home");

    let result = library.choose_home().run(&HomeLocation::PlaylistFiles {
        music_dir: root.join("Nope"),
        playlist_dir: root.join("Playlists"),
    });

    assert!(result.is_err());
    assert!(library.homes().home().unwrap().is_none());
}

#[test]
fn first_sync_adds_every_home_track_with_its_home_id() {
    let root = home_root("first-sync");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(&root.join("Music/b.mp3"), "");
    let library = library_at_home(&root);

    let report = library.sync().run().unwrap();

    assert_eq!(report.added, 2);
    assert!(
        library
            .catalog()
            .track_id_for_home_id("b.mp3")
            .unwrap()
            .is_some()
    );
}

#[test]
fn syncing_twice_with_no_change_adds_nothing() {
    let root = home_root("idempotent");
    write_file(&root.join("Music/a.mp3"), "");
    let library = library_at_home(&root);
    library.sync().run().unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(
        (report.added, report.updated, report.marked_absent),
        (0, 1, 0)
    );
    assert_eq!(library.catalog().tracks().unwrap().len(), 1);
}

#[test]
fn a_track_removed_from_the_home_is_marked_absent_not_deleted() {
    let root = home_root("absent");
    write_file(&root.join("Music/a.mp3"), "");
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    let id = catalog_id(&library, "a.mp3");
    std::fs::remove_file(root.join("Music/a.mp3")).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(report.marked_absent, 1);
    assert!(library.catalog().tracks().unwrap().is_empty());
    assert!(library.catalog().track(id).unwrap().is_some());
}

#[test]
fn a_restored_track_comes_back_with_its_labels() {
    let root = home_root("restored");
    write_file(&root.join("Music/a.mp3"), "");
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    let id = catalog_id(&library, "a.mp3");
    library.catalog().assign(id, "flow", fit(5)).unwrap();
    std::fs::remove_file(root.join("Music/a.mp3")).unwrap();
    library.sync().run().unwrap();
    write_file(&root.join("Music/a.mp3"), "");

    let report = library.sync().run().unwrap();

    assert_eq!(report.restored, 1);
    assert_eq!(fit_of(&library, "a.mp3", "flow"), Some(5));
}

#[test]
fn a_playlist_line_for_a_missing_file_is_reported_and_sync_completes() {
    let root = home_root("skip-report");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(
        &root.join("Playlists/flow.m3u8"),
        "../Music/gone.mp3\n../Music/a.mp3\n",
    );
    let library = library_at_home(&root);

    let report = library.sync().run().unwrap();

    assert_eq!((report.added, report.skipped.len()), (1, 1));
    assert_eq!(report.skipped[0].reason, SkipReason::FileNotFound);
}

#[test]
fn choosing_a_different_home_unlinks_training_playlists_but_keeps_labels() {
    let root = home_root("rehome");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/a.mp3\n");
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    mark(&library, "flow.m3u8");
    library.sync().run().unwrap();
    let other = home_root("rehome-other");

    let report = library
        .choose_home()
        .run(&playlist_location(&other))
        .unwrap();

    assert_eq!(report.unlinked_labels, vec!["flow".to_string()]);
    assert!(library.homes().training_playlists().unwrap().is_empty());
    assert_eq!(
        library.catalog().labels_for(TrackId(1)).unwrap()[0].fit,
        Some(fit(4))
    );
}

#[test]
fn a_genre_token_naming_a_tag_gives_a_confirmed_label() {
    let root = home_root("genre-label");
    song_with_genre(&root.join("Music/tagged.mp3"), "Deep House; flowing");
    write_file(&root.join("Music/example.mp3"), "");
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    let example = catalog_id(&library, "example.mp3");
    library
        .catalog()
        .assign(example, "FLOWING", fit(5))
        .unwrap();

    library.sync().run().unwrap();

    assert_eq!(
        fit_of(&library, "tagged.mp3", "FLOWING"),
        Some(Fit::SEED.value())
    );
}

#[test]
fn an_ignored_genre_token_gives_no_label() {
    let root = home_root("genre-ignored");
    song_with_genre(&root.join("Music/tagged.mp3"), "Electronic");
    write_file(&root.join("Music/example.mp3"), "");
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    let example = catalog_id(&library, "example.mp3");
    library
        .catalog()
        .assign(example, "Electronic", fit(5))
        .unwrap();
    library.ignored_genres().ignore("Electronic").unwrap();

    library.sync().run().unwrap();

    assert_eq!(fit_of(&library, "tagged.mp3", "Electronic"), None);
}

#[test]
fn the_standing_says_what_the_last_read_found() {
    let root = home_root("read-counts");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(&root.join("Music/b.mp3"), "");
    let library = library_at_home(&root);
    library.sync().run().unwrap();
    std::fs::remove_file(root.join("Music/b.mp3")).unwrap();
    write_file(&root.join("Music/c.mp3"), "");

    library.sync().run().unwrap();

    let standing = library.standing().run().unwrap();
    assert_eq!(
        standing.last_read,
        Some(curria::ReadCounts {
            new_songs: 1,
            retagged: 0,
            removed: 1,
        })
    );
}

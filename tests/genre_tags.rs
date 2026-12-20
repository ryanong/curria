//! A song's tags written into the genre tag of its audio files.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

use std::path::{Path, PathBuf};

use curria::Library;
use curria::catalog::home::file_genre::{read_file_genre, write_file_genre};
use curria::catalog::{Fit, TrackId, TrackMetadata};

/// A copy of the tone fixture in a fresh folder, with `genre` as its genre.
fn song_file(name: &str, genre: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("curria-genre-tags-{unique}-{name}"));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join(format!("{name}.mp3"));
    std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
    write_file_genre(&file, genre).unwrap();
    file
}

fn add_song(library: &Library, file: &Path, title: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: file.to_string_lossy().into_owned(),
            title: Some(title.into()),
            artist: Some("Curria".into()),
            ..Default::default()
        })
        .unwrap()
}

fn fully(library: &Library, song: TrackId, tag: &str) {
    library
        .catalog()
        .assign(song, tag, Fit::new(5).unwrap())
        .unwrap();
}

#[test]
fn a_tag_added_is_appended_to_the_file_genre() {
    let library = Library::in_memory().unwrap();
    let file = song_file("added", "Deep House, Tribal");
    let song = add_song(&library, &file, "Added");
    fully(&library, song, "FLOWING");

    library.rewrite_genres().run(&[song]).unwrap();

    assert_eq!(
        read_file_genre(&file).as_deref(),
        Some("Deep House; Tribal; FLOWING")
    );
}

#[test]
fn a_tag_removed_leaves_the_file_genre() {
    let library = Library::in_memory().unwrap();
    let file = song_file("removed", "Deep House; flowing");
    let song = add_song(&library, &file, "Removed");
    fully(&library, song, "FLOWING");
    library.catalog().undo_rating(song, "FLOWING").unwrap();
    let other = add_song(&library, &song_file("other", ""), "Other");
    fully(&library, other, "FLOWING");

    library.rewrite_genres().run(&[song]).unwrap();

    assert_eq!(read_file_genre(&file).as_deref(), Some("Deep House"));
}

#[test]
fn every_copy_of_a_song_is_rewritten() {
    let library = Library::in_memory().unwrap();
    let (first, second) = (song_file("first", "House"), song_file("second", "House"));
    let song = add_song(&library, &first, "Twice");
    add_song(&library, &second, "Twice");
    fully(&library, song, "FLOWING");

    let report = library.rewrite_genres().run(&[song]).unwrap();

    assert_eq!(report.written, 2);
    assert_eq!(read_file_genre(&second).as_deref(), Some("House; FLOWING"));
}

#[test]
fn a_file_that_cannot_be_written_is_reported() {
    let library = Library::in_memory().unwrap();
    let file = song_file("gone", "House");
    let song = add_song(&library, &file, "Gone");
    fully(&library, song, "FLOWING");
    std::fs::remove_file(&file).unwrap();

    let report = library.rewrite_genres().run(&[song]).unwrap();

    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.failed[0].track_id, song);
}

#[test]
fn undoing_a_tag_restores_the_file_genre() {
    let library = Library::in_memory().unwrap();
    let file = song_file("undo", "House");
    let song = add_song(&library, &file, "Undo");
    fully(&library, song, "FLOWING");
    library.rewrite_genres().run_queued().unwrap();

    library.catalog().undo_rating(song, "FLOWING").unwrap();
    library.rewrite_genres().run_queued().unwrap();

    assert_eq!(read_file_genre(&file).as_deref(), Some("House"));
}

#[test]
fn a_failed_write_is_tried_again_on_the_next_sync() {
    use curria::HomeLocation;
    use std::os::unix::fs::PermissionsExt;
    let file = song_file("retry", "House");
    let music_dir = file.parent().unwrap().to_path_buf();
    let playlist_dir = music_dir.join("Playlists");
    std::fs::create_dir_all(&playlist_dir).unwrap();
    let library = Library::in_memory().unwrap();
    let home = HomeLocation::PlaylistFiles {
        music_dir: music_dir.clone(),
        playlist_dir,
    };
    library.choose_home().run(&home).unwrap();
    library.sync().run().unwrap();
    let song = library
        .catalog()
        .track_id_for_home_id("retry.mp3")
        .unwrap()
        .unwrap();
    fully(&library, song, "FLOWING");
    let locked = std::fs::Permissions::from_mode(0o555);
    std::fs::set_permissions(&music_dir, locked).unwrap();
    let first = library.rewrite_genres().run_queued().unwrap();
    std::fs::set_permissions(&music_dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    let report = library.sync().run().unwrap();

    assert_eq!(first.failed.len(), 1);
    assert_eq!(report.genre_writes.written, 1);
    assert_eq!(read_file_genre(&file).as_deref(), Some("House; FLOWING"));
}

// ── Renaming and deleting a tag ─────────────────────────────────────────

fn tags_of(library: &Library, song: TrackId) -> Vec<String> {
    let labels = library.catalog().labels_for(song).unwrap();
    labels.into_iter().map(|label| label.name).collect()
}

#[test]
fn a_tag_cannot_be_renamed_to_another_tag_in_any_capitals() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, &song_file("collide", ""), "Collide");
    fully(&library, song, "FLOWING");
    fully(&library, song, "STACCATO");

    let refused = library.rename_tag().run("FLOWING", "staccato");

    assert_eq!(
        refused.unwrap_err().to_string(),
        "You already have a tag called STACCATO."
    );
}

#[test]
fn a_tag_cannot_be_renamed_to_nothing() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, &song_file("empty-name", ""), "Empty");
    fully(&library, song, "FLOWING");

    assert!(library.rename_tag().run("FLOWING", "  ").is_err());
}

#[test]
fn renaming_a_tag_renames_it_in_curria_and_in_the_genre_field() {
    let library = Library::in_memory().unwrap();
    let file = song_file("rename", "House");
    let song = add_song(&library, &file, "Rename");
    fully(&library, song, "STACATO");
    library.rewrite_genres().run_queued().unwrap();

    library.rename_tag().run("STACATO", "STACCATO").unwrap();
    library.rewrite_genres().run_queued().unwrap();

    assert_eq!(tags_of(&library, song), ["STACCATO"]);
    assert_eq!(read_file_genre(&file).as_deref(), Some("House; STACCATO"));
}

#[test]
fn deleting_a_tag_removes_it_from_every_song_and_genre_field() {
    let library = Library::in_memory().unwrap();
    let file = song_file("delete", "House");
    let song = add_song(&library, &file, "Delete");
    fully(&library, song, "CHAOS");
    library.rewrite_genres().run_queued().unwrap();

    library.delete_tag().run("CHAOS").unwrap();
    library.rewrite_genres().run_queued().unwrap();

    assert!(tags_of(&library, song).is_empty());
    assert_eq!(read_file_genre(&file).as_deref(), Some("House"));
}

#[test]
fn a_deleted_tag_is_not_suggested_again() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, &song_file("unsuggested", ""), "Unsuggested");
    fully(&library, song, "CHAOS");
    library.delete_tag().run("CHAOS").unwrap();

    let suggested = library.catalog().suggest(song, "CHAOS").unwrap();

    assert!(!suggested);
}

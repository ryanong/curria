//! Backing up the library, putting a backup back, and deleting it.

use std::path::{Path, PathBuf};

use curria::backups::{LibraryBackups, LibraryFiles};
use curria::catalog::TrackMetadata;
use curria::{Config, Library};

struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("curria-backups-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Self { dir }
    }

    fn db(&self) -> PathBuf {
        self.dir.join("library.db")
    }

    fn backups(&self) -> LibraryBackups {
        LibraryBackups::in_dir(&self.dir.join("backups"))
    }

    fn files(&self) -> LibraryFiles {
        LibraryFiles::new(&self.db(), self.backups())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn open(db: &Path) -> Library {
    Library::open_with(db, Config::default()).unwrap()
}

fn add_song(library: &Library, title: &str) {
    let metadata = TrackMetadata {
        path: format!("/music/{title}.mp3"),
        title: Some(title.to_string()),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap();
}

fn song_count(db: &Path) -> i64 {
    open(db)
        .db()
        .conn()
        .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn a_backup_holds_a_change_made_just_before_it() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    add_song(&library, "Just added");

    let backup = scratch.backups().back_up(library.db().conn()).unwrap();

    assert_eq!(song_count(&backup.path), 1);
}

#[test]
fn backups_are_listed_newest_first() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    let older = scratch.backups().back_up(library.db().conn()).unwrap();
    let newer = scratch.backups().back_up(library.db().conn()).unwrap();

    let listed = scratch.backups().list().unwrap();

    assert_eq!(listed, [newer, older]);
}

#[test]
fn an_eleventh_backup_deletes_the_oldest() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    let first = scratch.backups().back_up(library.db().conn()).unwrap();
    for _ in 0..10 {
        scratch.backups().back_up(library.db().conn()).unwrap();
    }

    let listed = scratch.backups().list().unwrap();

    assert_eq!(listed.len(), 10);
    assert!(!first.path.exists());
}

fn songs_in(library: &Library) -> i64 {
    library
        .db()
        .conn()
        .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn restoring_puts_the_backup_in_place_and_backs_up_the_current_library() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    add_song(&library, "Yesterday");
    let yesterday = scratch.backups().back_up(library.db().conn()).unwrap();
    add_song(&library, "Today");

    let safety = scratch.files().restore(&yesterday).unwrap();

    assert_eq!(song_count(&safety.path), 2);
    assert_eq!(songs_in(&library), 1);
}

#[test]
fn a_failed_restore_leaves_the_current_library() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    add_song(&library, "Today");
    std::fs::create_dir_all(scratch.dir.join("backups")).unwrap();
    let broken = scratch
        .dir
        .join("backups")
        .join("library-000000000000001.db");
    std::fs::write(&broken, "not a database").unwrap();
    let broken = scratch.backups().list().unwrap().pop().unwrap();

    let result = scratch.files().restore(&broken);

    assert!(result.is_err());
    assert_eq!(songs_in(&library), 1);
}

#[test]
fn deleting_backs_up_the_library_and_leaves_an_empty_one() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    add_song(&library, "Kept in the backup");

    let safety = scratch.files().delete().unwrap();

    assert_eq!(song_count(&safety.path), 1);
    assert_eq!(songs_in(&library), 0);
}

#[test]
fn the_open_library_can_be_written_after_a_restore() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    let empty = scratch.backups().back_up(library.db().conn()).unwrap();
    add_song(&library, "Before");

    scratch.files().restore(&empty).unwrap();
    add_song(&library, "After");

    assert_eq!(songs_in(&library), 1);
}

#[test]
fn the_library_size_counts_its_files() {
    let scratch = Scratch::new();
    let library = open(&scratch.db());
    add_song(&library, "Any");

    let size = scratch.files().size_bytes();

    assert!(size >= std::fs::metadata(scratch.db()).unwrap().len());
    assert!(size > 0);
}

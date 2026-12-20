//! Turning the genres and playlists a DJ already keeps into tags, journeys
//! or ignored items after a sync.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

use std::path::{Path, PathBuf};

use curria::Library;
use curria::catalog::home::{HomeLocation, HomePlaylistId};
use curria::catalog::playlist_reviews::PlaylistChoice;
use curria::catalog::{Fit, TrackId};

/// A fresh home root holding `Music/` and `Playlists/`.
fn home_root(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("curria-review-{name}-{unique}"));
    std::fs::create_dir_all(root.join("Music")).unwrap();
    std::fs::create_dir_all(root.join("Playlists")).unwrap();
    root
}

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

fn write_file(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

/// A synced library whose home is a playlist-file home at `root`.
fn synced_library(root: &Path) -> Library {
    let library = Library::in_memory().unwrap();
    library
        .choose_home()
        .run(&HomeLocation::PlaylistFiles {
            music_dir: root.join("Music"),
            playlist_dir: root.join("Playlists"),
        })
        .unwrap();
    library.sync().run().unwrap();
    library
}

fn song(library: &Library, home_id: &str) -> TrackId {
    library
        .catalog()
        .track_id_for_home_id(home_id)
        .unwrap()
        .unwrap()
}

fn fit_of(library: &Library, song: TrackId, tag: &str) -> Option<Fit> {
    library
        .catalog()
        .labels_for(song)
        .unwrap()
        .into_iter()
        .find(|label| label.name == tag)
        .and_then(|label| label.fit)
}

fn pending_tokens(library: &Library) -> Vec<(String, usize)> {
    library
        .import_review()
        .pending_genres()
        .unwrap()
        .into_iter()
        .map(|pending| (pending.token, pending.songs.len()))
        .collect()
}

#[test]
fn genre_tokens_are_offered_with_their_song_counts() {
    let root = home_root("offered");
    song_with_genre(&root.join("Music/a.mp3"), "Tribal; House");
    song_with_genre(&root.join("Music/b.mp3"), "tribal");
    let library = synced_library(&root);

    assert_eq!(
        pending_tokens(&library),
        [("Tribal".to_string(), 2), ("House".to_string(), 1)]
    );
}

#[test]
fn making_a_genre_a_tag_confirms_it_on_its_songs() {
    let root = home_root("make-tag");
    song_with_genre(&root.join("Music/a.mp3"), "Tribal");
    song_with_genre(&root.join("Music/b.mp3"), "House, tribal");
    let library = synced_library(&root);

    let tag = library.import_review().make_genre_tag("Tribal").unwrap();

    assert_eq!(tag, "TRIBAL");
    assert_eq!(
        fit_of(&library, song(&library, "a.mp3"), "TRIBAL"),
        Some(Fit::SEED)
    );
    assert_eq!(
        fit_of(&library, song(&library, "b.mp3"), "TRIBAL"),
        Some(Fit::SEED)
    );
    assert_eq!(pending_tokens(&library), [("House".to_string(), 1)]);
}

#[test]
fn an_ignored_genre_is_not_offered_again() {
    let root = home_root("ignore");
    song_with_genre(&root.join("Music/a.mp3"), "Electronic");
    let library = synced_library(&root);

    library.import_review().ignore_genre("Electronic").unwrap();

    assert!(pending_tokens(&library).is_empty());
    assert!(library.ignored_genres().is_ignored("Electronic").unwrap());
}

#[test]
fn a_genre_and_a_playlist_with_the_same_name_become_one_tag() {
    let root = home_root("same-name");
    song_with_genre(&root.join("Music/a.mp3"), "deep");
    song_with_genre(&root.join("Music/b.mp3"), "House");
    write_file(&root.join("Playlists/Deep.m3u8"), "../Music/b.mp3\n");
    let library = synced_library(&root);
    let review = library.import_review();

    review.make_genre_tag("deep").unwrap();
    review
        .choose_playlist(&HomePlaylistId("Deep.m3u8".into()), PlaylistChoice::Tag)
        .unwrap();

    assert_eq!(
        library.catalog().labels_in_creation_order().unwrap(),
        ["DEEP"]
    );
    assert_eq!(
        fit_of(&library, song(&library, "b.mp3"), "DEEP"),
        Some(Fit::SEED)
    );
}

#[test]
fn a_playlist_chosen_as_a_journey_becomes_a_journey_in_order() {
    let root = home_root("journey");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(&root.join("Music/b.mp3"), "");
    write_file(
        &root.join("Playlists/Sunday Wave.m3u8"),
        "../Music/b.mp3\n../Music/a.mp3\n",
    );
    let library = synced_library(&root);
    let playlist = HomePlaylistId("Sunday Wave.m3u8".into());

    library
        .import_review()
        .choose_playlist(&playlist, PlaylistChoice::Journey)
        .unwrap();

    let entry = &library.sets().list().unwrap()[0];
    let journey = library.sets().open(entry.id).unwrap();
    assert_eq!(journey.name, "Sunday Wave");
    assert_eq!(journey.sections().len(), 1);
    assert_eq!(
        journey.songs().collect::<Vec<_>>(),
        [song(&library, "b.mp3"), song(&library, "a.mp3")]
    );
}

#[test]
fn a_reviewed_playlist_is_not_offered_again() {
    let root = home_root("reviewed");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(&root.join("Playlists/Afro.m3u8"), "../Music/a.mp3\n");
    let library = synced_library(&root);
    let review = library.import_review();

    review
        .choose_playlist(&HomePlaylistId("Afro.m3u8".into()), PlaylistChoice::Ignored)
        .unwrap();

    assert!(review.pending_playlists().unwrap().is_empty());
}

// ── End to end ──────────────────────────────────────────────────────────

fn file_genre(root: &Path, file: &str) -> Option<String> {
    curria::catalog::home::file_genre::read_file_genre(&root.join("Music").join(file))
}

#[test]
fn a_reviewed_library_keeps_its_genres_and_labels_through_a_tag_an_undo_and_a_sync() {
    let root = home_root("end-to-end");
    song_with_genre(&root.join("Music/a.mp3"), "Tribal; House");
    song_with_genre(&root.join("Music/b.mp3"), "Tribal");
    song_with_genre(&root.join("Music/c.mp3"), "Electronic");
    write_file(
        &root.join("Playlists/Calm.m3u8"),
        "#EXTM3U\n../Music/a.mp3\n../Music/b.mp3\n",
    );
    let library = synced_library(&root);
    let review = library.import_review();
    let tribal = review.make_genre_tag("Tribal").unwrap();
    review.ignore_genre("House").unwrap();
    review.ignore_genre("Electronic").unwrap();
    review
        .choose_playlist(&HomePlaylistId("Calm.m3u8".into()), PlaylistChoice::Journey)
        .unwrap();
    library.rewrite_genres().run_queued().unwrap();
    let c = song(&library, "c.mp3");

    library
        .catalog()
        .assign(c, &tribal, Fit::new(5).unwrap())
        .unwrap();
    library.rewrite_genres().run_queued().unwrap();
    let tagged = file_genre(&root, "c.mp3");
    library.catalog().undo_rating(c, &tribal).unwrap();
    library.rewrite_genres().run_queued().unwrap();
    library.sync().run().unwrap();

    assert_eq!(tagged, Some(format!("Electronic; {tribal}")));
    assert_eq!(file_genre(&root, "c.mp3").as_deref(), Some("Electronic"));
    assert_eq!(file_genre(&root, "a.mp3").as_deref(), Some("Tribal; House"));
    assert!(fit_of(&library, song(&library, "a.mp3"), &tribal).is_some());
    assert!(fit_of(&library, song(&library, "b.mp3"), &tribal).is_some());
    assert_eq!(fit_of(&library, c, &tribal), None);
    assert_eq!(pending_tokens(&library), []);
    assert!(
        library
            .import_review()
            .pending_playlists()
            .unwrap()
            .is_empty()
    );
}

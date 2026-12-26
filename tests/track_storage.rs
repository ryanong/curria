//! Storing tracks: adding, merging, filtering by label and removing them.

mod support;

use curria::{Library, TrackOrder};
use support::{fit, sample_metadata, store_chunks, temp_db_path, test_library};

#[test]
fn test_store_upsert_and_query_tracks() {
    let library = test_library();

    // Insert tracks
    let id1 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    let id2 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track2.mp3"))
        .unwrap();
    assert_ne!(id1, id2);

    // Query all tracks
    let tracks = library.catalog().tracks().unwrap();
    assert_eq!(tracks.len(), 2);

    // Verify fields
    let t1 = tracks.iter().find(|t| t.id() == id1).unwrap();
    assert_eq!(t1.tags.title.as_deref(), Some("Track /music/track1.mp3"));
    assert_eq!(t1.tags.artist.as_deref(), Some("Test Artist"));
    assert_eq!(t1.tags.bpm, Some(128.0));
    assert_eq!(t1.tags.key.as_deref(), Some("Am"));
}

#[test]
fn test_store_upsert_track_idempotent() {
    let library = test_library();

    let id1 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    let id2 = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track1.mp3"))
        .unwrap();
    assert_eq!(id1, id2, "Upserting same path should return same ID");

    let tracks = library.catalog().tracks().unwrap();
    assert_eq!(tracks.len(), 1, "Should not create duplicate entries");
}

#[test]
fn test_store_upsert_track_coalesce() {
    let library = test_library();

    // Insert with partial data
    let mut meta1 = curria::catalog::TrackMetadata {
        path: "/music/track.mp3".to_string(),
        title: Some("Original Title".to_string()),
        artist: None,
        ..Default::default()
    };
    library.catalog().upsert_track(&meta1).unwrap();

    // Upsert with different fields filled
    meta1.title = None; // should keep original
    meta1.artist = Some("New Artist".to_string());
    library.catalog().upsert_track(&meta1).unwrap();

    let tracks = library.catalog().tracks().unwrap();
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].tags.title.as_deref(), Some("Original Title"));
    assert_eq!(tracks[0].tags.artist.as_deref(), Some("New Artist"));
}

#[test]
fn test_store_get_all_tracks_with_label_filter() {
    let library = test_library();
    let belongs = library
        .catalog()
        .upsert_track(&sample_metadata("/music/belongs.mp3"))
        .unwrap();
    let suggested = library
        .catalog()
        .upsert_track(&sample_metadata("/music/suggested.mp3"))
        .unwrap();
    let rejected = library
        .catalog()
        .upsert_track(&sample_metadata("/music/rejected.mp3"))
        .unwrap();
    library.catalog().seed(belongs, "house").unwrap();
    library.catalog().suggest(suggested, "house").unwrap();
    library.catalog().assign(rejected, "house", fit(1)).unwrap();

    let filtered: Vec<_> = library
        .catalog()
        .tracks_with_label("house")
        .unwrap()
        .iter()
        .map(|t| t.id())
        .collect();

    assert_eq!(filtered, vec![belongs, suggested]);
}

#[test]
fn the_label_filter_includes_partly_tracks_but_not_rejected_ones() {
    let library = test_library();
    for (path, value) in [
        ("/music/2.mp3", 2),
        ("/music/3.mp3", 3),
        ("/music/4.mp3", 4),
    ] {
        let id = library
            .catalog()
            .upsert_track(&sample_metadata(path))
            .unwrap();
        library.catalog().assign(id, "STILL", fit(value)).unwrap();
    }

    let listed = library
        .list_tracks()
        .run(Some("STILL"), TrackOrder::Id)
        .unwrap();

    let paths: Vec<_> = listed.iter().map(|l| l.track.path()).collect();
    assert_eq!(paths, ["/music/3.mp3", "/music/4.mp3"]);
}

#[test]
fn test_store_remove_track_cascades() {
    let library = test_library();
    let id = library
        .catalog()
        .upsert_track(&sample_metadata("/music/track.mp3"))
        .unwrap();
    library.catalog().seed(id, "house").unwrap();
    store_chunks(
        &library,
        id,
        &[(0.0, vec![0.0; 512]), (10.0, vec![0.1; 512])],
    );

    library.catalog().remove_track(id).unwrap();

    let tracks = library.catalog().tracks().unwrap();
    assert!(tracks.is_empty());

    let labels = library.catalog().labels_for(id).unwrap();
    assert!(labels.is_empty());

    let emb = library.embeddings().mean_embedding(id).unwrap();
    assert!(emb.is_none());

    assert!(
        library
            .embeddings()
            .chunk_embeddings(id)
            .unwrap()
            .is_empty(),
        "chunk embeddings must cascade with the track"
    );
}

#[test]
fn a_write_waits_for_another_librarys_write_lock() {
    let path = temp_db_path("busy-wait");
    let holder = Library::open_with(&path, curria::Config::default()).unwrap();
    let writer = Library::open_with(&path, curria::Config::default()).unwrap();
    holder.db().conn().execute_batch("BEGIN IMMEDIATE").unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        holder.db().conn().execute_batch("COMMIT").unwrap();
    });

    let written = writer
        .catalog()
        .upsert_track(&sample_metadata("/music/queued.mp3"));

    release.join().unwrap();
    assert!(
        written.is_ok(),
        "write failed instead of waiting: {written:?}"
    );
}

//! Sets: kept as they are edited, and in a library from before them.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

use curria::catalog::home::HomeLibrary;
use curria::catalog::home::playlist_files::PlaylistFileHome;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::repository::{ChunkEmbedding, EmbeddingRepository, TrackEmbedding};
use curria::sets::{NextMode, Place};
use curria::{HomeLocation, Library};

fn add_track(library: &Library, path: &str) -> TrackId {
    library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            ..Default::default()
        })
        .unwrap()
}

fn temp_db(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("curria-{name}-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    path
}

#[test]
fn a_moved_song_is_in_its_new_place_after_reopening() {
    let path = temp_db("set-reopen");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let a = add_track(&library, "/music/a.mp3");
    let b = add_track(&library, "/music/b.mp3");
    let mut set = library.sets().create("Friday").unwrap();
    set.place(a, Place::new(0, 0)).unwrap();
    set.place(b, Place::new(0, 1)).unwrap();
    library.save_set(&set).unwrap();
    set.place(b, Place::new(2, 0)).unwrap();
    library.save_set(&set).unwrap();
    drop(library);

    let reopened = Library::open_with(&path, Default::default()).unwrap();
    let stored = reopened.sets().open(set.id).unwrap();

    assert_eq!(stored, set);
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_song_knows_its_section_and_place_in_each_set() {
    let library = Library::in_memory().unwrap();
    let a = add_track(&library, "/music/a.mp3");
    let b = add_track(&library, "/music/b.mp3");
    let mut set = library.sets().create("Sunday Wave").unwrap();
    set.place(a, Place::new(1, 0)).unwrap();
    set.place(b, Place::new(1, 1)).unwrap();
    library.save_set(&set).unwrap();
    let middle = set.sections()[1].name.clone();

    let places = library.sets().places_of(b).unwrap();

    assert_eq!(places.len(), 1);
    assert_eq!(
        (
            places[0].set_name.as_str(),
            places[0].section.as_str(),
            places[0].place
        ),
        ("Sunday Wave", middle.as_str(), 2)
    );
}

#[test]
fn sets_are_listed_by_name_oldest_first() {
    let library = Library::in_memory().unwrap();
    library.sets().create("Friday").unwrap();
    library.sets().create("Sunday").unwrap();

    let names: Vec<_> = library
        .sets()
        .list()
        .unwrap()
        .into_iter()
        .map(|entry| entry.name)
        .collect();

    assert_eq!(names, ["Friday", "Sunday"]);
}

#[test]
fn each_listed_set_counts_its_songs_and_their_length() {
    let library = Library::in_memory().unwrap();
    let add = |path: &str, secs: f64| {
        library
            .catalog()
            .upsert_track(&TrackMetadata {
                path: path.to_string(),
                duration_secs: Some(secs),
                ..Default::default()
            })
            .unwrap()
    };
    let a = add("/music/a.mp3", 200.0);
    let b = add("/music/b.mp3", 100.0);
    let mut friday = library.sets().create("Friday").unwrap();
    friday.place(a, Place::new(0, 0)).unwrap();
    friday.place(b, Place::new(0, 1)).unwrap();
    library.save_set(&friday).unwrap();
    library.sets().create("Sunday").unwrap();

    let sizes: Vec<_> = library
        .sets()
        .list()
        .unwrap()
        .into_iter()
        .map(|entry| (entry.song_count, entry.length_secs, entry.songs.len()))
        .collect();

    assert_eq!(sizes, [(2, 300.0, 2), (0, 0.0, 0)]);
}

#[test]
fn a_deleted_set_is_gone_and_its_songs_stay_in_the_library() {
    let library = Library::in_memory().unwrap();
    let a = add_track(&library, "/music/a.mp3");
    let mut set = library.sets().create("Friday").unwrap();
    set.place(a, Place::new(0, 0)).unwrap();
    library.save_set(&set).unwrap();

    library.sets().delete(set.id).unwrap();

    assert!(library.sets().list().unwrap().is_empty());
    assert!(library.sets().open(set.id).is_err());
    let tracks: i64 = library
        .db()
        .conn()
        .query_row("SELECT COUNT(*) FROM tracks", [], |row| row.get(0))
        .unwrap();
    assert_eq!(tracks, 1);
}

/// A library whose home is a folder of songs `a`..`d` and playlist files.
fn library_at_home(name: &str) -> (std::path::PathBuf, Library) {
    let root = temp_db(name).with_extension("home");
    for folder in ["Music", "Playlists"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    for song in ["a", "b", "c", "d"] {
        std::fs::write(root.join(format!("Music/{song}.mp3")), "").unwrap();
    }
    let library = Library::in_memory().unwrap();
    let home = HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    };
    library.choose_home().run(&home).unwrap();
    library.sync().run().unwrap();
    (root, library)
}

fn song(library: &Library, name: &str) -> TrackId {
    let home_id = format!("{name}.mp3");
    library
        .catalog()
        .track_id_for_home_id(&home_id)
        .unwrap()
        .unwrap()
}

/// The playlist's songs as the home reads them back.
fn members(root: &std::path::Path, playlist: &str) -> Vec<String> {
    let home = PlaylistFileHome::new(root.join("Music"), root.join("Playlists"));
    let snapshot = home.read().unwrap();
    let node = snapshot.playlists.iter().find(|p| p.name == playlist);
    let members = &node.expect("no such playlist").members;
    members.iter().map(|member| member.0.clone()).collect()
}

#[test]
fn a_sent_set_becomes_a_playlist_in_set_order_across_sections() {
    let (root, library) = library_at_home("send-order");
    let mut set = library.sets().create("Friday").unwrap();
    set.place(song(&library, "c"), Place::new(0, 0)).unwrap();
    set.place(song(&library, "a"), Place::new(1, 0)).unwrap();
    set.place(song(&library, "d"), Place::new(2, 0)).unwrap();
    let change = library.send_set(&set).unwrap();

    library.approve_changes().run(&[change]).unwrap();

    assert_eq!(members(&root, "Friday"), ["c.mp3", "a.mp3", "d.mp3"]);
}

#[test]
fn a_hidden_song_is_sent_with_its_set() {
    let (root, library) = library_at_home("send-hidden");
    let mut set = library.sets().create("Friday").unwrap();
    set.place(song(&library, "c"), Place::new(0, 0)).unwrap();
    set.place(song(&library, "a"), Place::new(0, 1)).unwrap();
    library.catalog().hide(song(&library, "a")).unwrap();
    let change = library.send_set(&set).unwrap();

    library.approve_changes().run(&[change]).unwrap();

    assert_eq!(members(&root, "Friday"), ["c.mp3", "a.mp3"]);
}

#[test]
fn a_set_song_gone_from_the_home_is_left_out_and_named() {
    let (root, library) = library_at_home("send-missing");
    let mut set = library.sets().create("Friday").unwrap();
    set.place(song(&library, "a"), Place::new(0, 0)).unwrap();
    set.place(song(&library, "b"), Place::new(0, 1)).unwrap();
    let change = library.send_set(&set).unwrap();
    std::fs::remove_file(root.join("Music/b.mp3")).unwrap();

    let report = library.approve_changes().run(&[change]).unwrap();

    assert_eq!(members(&root, "Friday"), ["a.mp3"]);
    assert!(report.written[0].left_out[0].contains('b'));
}

#[test]
fn a_songs_details_list_its_sets_and_when_it_was_added() {
    let library = Library::in_memory().unwrap();
    let song = add_track(&library, "/music/a.mp3");
    let mut set = library.sets().create("Sunday Wave").unwrap();
    set.place(song, Place::new(0, 0)).unwrap();
    library.save_set(&set).unwrap();

    let details = library.song_details(song).unwrap();

    assert_eq!(details.sets[0].set_name, "Sunday Wave");
    assert!(!details.added_at.is_empty());
    assert!(details.sounds.is_empty());
}

#[test]
fn a_duplicated_set_has_the_same_songs_in_order_under_a_new_name() {
    let path = temp_db("set-duplicate");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let a = add_track(&library, "/music/a.mp3");
    let b = add_track(&library, "/music/b.mp3");
    let mut set = library.sets().create("Sunday Wave").unwrap();
    set.place(a, Place::new(0, 0)).unwrap();
    set.place(b, Place::new(2, 0)).unwrap();
    library.save_set(&set).unwrap();

    let copy = library.duplicate_set(&set).unwrap();

    let stored = library.sets().open(copy.id).unwrap();
    assert_eq!(stored.name, "Sunday Wave copy");
    assert_eq!(stored.sections(), set.sections());
}

/// Gives `id` a sound pointing along `direction`, the same at both ends.
fn sounds_like(library: &Library, id: TrackId, direction: [f32; 2]) {
    let chunk = |index: usize, offset_secs: f64| ChunkEmbedding {
        chunk_index: index,
        offset_secs,
        embedding: direction.to_vec(),
        tagging: Vec::new(),
    };
    let embedding = TrackEmbedding::from_chunks(vec![chunk(0, 0.0), chunk(1, 60.0)]);
    EmbeddingRepository::new(library.db().conn())
        .write(id, &embedding, 1)
        .unwrap();
}

#[test]
fn songs_after_a_song_are_ranked_alike_first_and_leave_out_the_set() {
    let path = temp_db("rank-after");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let ke_ahi = add_track(&library, "/music/ke-ahi.mp3");
    let in_set = add_track(&library, "/music/in-set.mp3");
    let near_copy = add_track(&library, "/music/near-copy.mp3");
    let different = add_track(&library, "/music/different.mp3");
    sounds_like(&library, ke_ahi, [1.0, 0.0]);
    sounds_like(&library, in_set, [1.0, 0.0]);
    sounds_like(&library, near_copy, [0.99, 0.1]);
    sounds_like(&library, different, [0.0, 1.0]);
    let mut set = library.sets().create("Sunday Wave").unwrap();
    set.place(ke_ahi, Place::new(0, 0)).unwrap();
    set.place(in_set, Place::new(0, 1)).unwrap();

    let ranked = library
        .rank_next_songs(&set, ke_ahi, NextMode::After)
        .unwrap();

    let ids: Vec<TrackId> = ranked.iter().map(|song| song.id).collect();
    assert_eq!(ids, [near_copy, different]);
}

#[test]
fn songs_before_a_song_are_ranked_by_how_they_lead_into_it() {
    let path = temp_db("rank-before");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let ke_ahi = add_track(&library, "/music/ke-ahi.mp3");
    let different = add_track(&library, "/music/different.mp3");
    let leads_in = add_track(&library, "/music/leads-in.mp3");
    sounds_like(&library, ke_ahi, [1.0, 0.0]);
    sounds_like(&library, different, [0.0, 1.0]);
    sounds_like(&library, leads_in, [0.99, 0.1]);
    let mut set = library.sets().create("Sunday Wave").unwrap();
    set.place(ke_ahi, Place::new(0, 0)).unwrap();

    let ranked = library
        .rank_next_songs(&set, ke_ahi, NextMode::Before)
        .unwrap();

    let ids: Vec<TrackId> = ranked.iter().map(|song| song.id).collect();
    assert_eq!(ids, [leads_in, different]);
}

#[test]
fn between_after_the_last_song_ranks_as_after() {
    let path = temp_db("rank-last");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let last = add_track(&library, "/music/last.mp3");
    let candidate = add_track(&library, "/music/candidate.mp3");
    sounds_like(&library, last, [1.0, 0.0]);
    sounds_like(&library, candidate, [0.6, 0.8]);
    let mut set = library.sets().create("Sunday Wave").unwrap();
    set.place(last, Place::new(2, 0)).unwrap();

    let between = library
        .rank_next_songs(&set, last, NextMode::Between)
        .unwrap();

    let after = library
        .rank_next_songs(&set, last, NextMode::After)
        .unwrap();
    assert_eq!(between, after);
}

#[test]
fn a_songs_fit_after_another_follows_the_tempo_set_for_it() {
    let path = temp_db("rank-tempo");
    let library = Library::open_with(&path, Default::default()).unwrap();
    let playing = add_track(&library, "/music/playing.mp3");
    let candidate = add_track(&library, "/music/candidate.mp3");
    sounds_like(&library, playing, [1.0, 0.0]);
    sounds_like(&library, candidate, [1.0, 0.0]);
    let mut set = library.sets().create("Sunday Wave").unwrap();
    set.place(playing, Place::new(0, 0)).unwrap();
    library.choose_tempo().set(playing, 100).unwrap();
    let fit = || {
        let ranked = library.rank_next_songs(&set, playing, NextMode::After);
        ranked.unwrap()[0].fit
    };

    library.choose_tempo().set(candidate, 100).unwrap();
    let alike = fit();
    library.choose_tempo().set(candidate, 130).unwrap();
    let apart = fit();

    assert!(apart < alike, "{alike} then {apart}");
}

//! Tests for syncing a home library: the schema it adds, training playlists,
//! and the playlist-file and Rekordbox homes.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

use curria::Library;
use curria::catalog::TrackMetadata;
use curria::catalog::{Fit, Provenance, TrackId};

fn test_library() -> Library {
    Library::in_memory().expect("Failed to open in-memory library")
}

fn temp_db_path(name: &str) -> std::path::PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("curria-sync-test-{name}-{unique}.db"))
}

fn track(library: &Library, path: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: path.to_string(),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

fn fit(value: u8) -> Fit {
    Fit::new(value).unwrap()
}

fn set_event_times(library: &Library, at: &str) {
    library
        .db()
        .conn()
        .execute("UPDATE label_events SET at = ?1", [at])
        .unwrap();
}

// ── Schema ──────────────────────────────────────────────────────────────

/// A database whose label log predates sync events: only `seed`, `user` and
/// `migration` sources, and every event carries a fit.
fn database_before_sync_events(name: &str) -> std::path::PathBuf {
    let path = temp_db_path(name);
    drop(Library::open_with(&path, Default::default()).unwrap());
    let conn = rusqlite::Connection::open(&path).unwrap();
    conn.execute_batch(
        "
        DROP TABLE schema_migrations;
        DROP TABLE label_events;
        CREATE TABLE label_events (
            id       INTEGER PRIMARY KEY AUTOINCREMENT,
            track_id INTEGER NOT NULL REFERENCES tracks(id) ON DELETE CASCADE,
            label    TEXT NOT NULL,
            fit      INTEGER NOT NULL CHECK(fit BETWEEN 1 AND 5),
            source   TEXT NOT NULL CHECK(source IN ('seed', 'user', 'migration')),
            at       TEXT NOT NULL DEFAULT (datetime('now'))
        );
        INSERT INTO tracks (path) VALUES ('/music/a.mp3');
        INSERT INTO track_labels (track_id, label, provenance, fit) VALUES (1, 'flow', 'original', 2);
        INSERT INTO label_events (track_id, label, fit, source, at) VALUES
            (1, 'flow', 4, 'migration', '2026-01-01 00:00:00'),
            (1, 'flow', 4, 'seed',      '2026-01-02 00:00:00'),
            (1, 'flow', 2, 'user',      '2026-01-03 00:00:00');
        ",
    )
    .unwrap();
    path
}

#[test]
fn opening_an_older_database_keeps_every_label_event() {
    let path = database_before_sync_events("keep-events");

    let library = Library::open_with(&path, Default::default()).unwrap();

    let events: Vec<(i64, String)> = library
        .db()
        .conn()
        .prepare("SELECT fit, source FROM label_events ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        events,
        vec![
            (4, "migration".to_string()),
            (4, "seed".to_string()),
            (2, "user".to_string())
        ]
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn an_older_database_accepts_withdrawals_after_opening() {
    let path = database_before_sync_events("accept-sync");
    let library = Library::open_with(&path, Default::default()).unwrap();
    library.catalog().rate(TrackId(1), "flow", fit(5)).unwrap();

    let withdrawn = library
        .catalog()
        .withdraw_positive(TrackId(1), "flow")
        .unwrap();

    assert!(withdrawn);
    let _ = std::fs::remove_file(&path);
}

// ── Withdrawal ──────────────────────────────────────────────────────────

#[test]
fn withdrawing_a_positive_keeps_the_row_without_a_fit() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.catalog().assign(id, "flow", fit(5)).unwrap();

    library.catalog().withdraw_positive(id, "flow").unwrap();

    let labels = library.catalog().labels_for(id).unwrap();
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
    library.catalog().assign(id, "flow", fit(1)).unwrap();

    let withdrawn = library.catalog().withdraw_positive(id, "flow").unwrap();

    assert!(!withdrawn);
    assert_eq!(
        library.catalog().labels_for(id).unwrap()[0].fit,
        Some(fit(1))
    );
}

#[test]
fn a_withdrawn_positive_no_longer_trains() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.catalog().seed(id, "flow").unwrap();

    library.catalog().withdraw_positive(id, "flow").unwrap();

    assert!(library.catalog().training_set(None).unwrap().is_empty());
}

#[test]
fn training_as_of_before_a_withdrawal_still_includes_the_positive() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.catalog().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");
    library.catalog().withdraw_positive(id, "flow").unwrap();

    let before = library.catalog().normalize_time("2026-03-01").unwrap();
    let set = library.catalog().training_set(Some(&before)).unwrap();

    assert_eq!(set[0].1.positives, vec!["flow".to_string()]);
}

#[test]
fn training_as_of_after_a_withdrawal_excludes_the_positive() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.catalog().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");
    library.catalog().withdraw_positive(id, "flow").unwrap();

    let later = library.catalog().now().unwrap();
    let set = library.catalog().training_set(Some(&later)).unwrap();

    assert!(set.is_empty());
}

// ── Staleness ───────────────────────────────────────────────────────────

#[test]
fn a_label_whose_playlist_changed_after_training_is_flagged() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.catalog().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");
    library.catalog().withdraw_positive(id, "flow").unwrap();

    let changed = library
        .catalog()
        .labels_changed_since("2026-02-01 00:00:00")
        .unwrap();

    assert_eq!(changed, vec!["flow".to_string()]);
}

#[test]
fn a_label_unchanged_since_training_is_not_flagged() {
    let library = test_library();
    let id = track(&library, "/music/a.mp3");
    library.catalog().seed(id, "flow").unwrap();
    set_event_times(&library, "2026-01-10 00:00:00");

    let changed = library
        .catalog()
        .labels_changed_since("2026-02-01 00:00:00")
        .unwrap();

    assert!(changed.is_empty());
}

// ── Playlist-file home ──────────────────────────────────────────────────

use curria::catalog::home::playlist_files::PlaylistFileHome;
use curria::catalog::home::{
    HomeLibrary, HomePlaylistId, HomeTrackId, PlaylistKind, SkipReason, WriteReadiness,
};
use std::path::{Path, PathBuf};

/// A fresh home root holding `Music/` and `Playlists/`.
fn home_root(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!("curria-home-{name}-{unique}"));
    std::fs::create_dir_all(root.join("Music")).unwrap();
    std::fs::create_dir_all(root.join("Playlists")).unwrap();
    root
}

fn write_file(path: &Path, contents: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn playlist_home(root: &Path) -> PlaylistFileHome {
    PlaylistFileHome::new(root.join("Music"), root.join("Playlists"))
}

fn members_of(home: &PlaylistFileHome, playlist: &str) -> Vec<String> {
    let snapshot = home.read().unwrap();
    let node = snapshot
        .playlists
        .iter()
        .find(|p| p.id.0 == playlist)
        .unwrap();
    node.members.iter().map(|m| m.0.clone()).collect()
}

#[test]
fn playlist_files_identify_tracks_by_path_under_the_music_directory() {
    let root = home_root("track-ids");
    write_file(&root.join("Music/Artist/a.mp3"), "");
    write_file(&root.join("Music/notes.txt"), "");

    let snapshot = playlist_home(&root).read().unwrap();

    let ids: Vec<_> = snapshot.tracks.iter().map(|t| t.id.0.as_str()).collect();
    assert_eq!(ids, vec!["Artist/a.mp3"]);
}

#[test]
fn playlist_files_resolve_relative_entries_from_the_playlist_directory() {
    let root = home_root("relative");
    write_file(&root.join("Music/track.mp3"), "");
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/track.mp3\n");

    let members = members_of(&playlist_home(&root), "flow.m3u8");

    assert_eq!(members, vec!["track.mp3"]);
}

#[test]
fn playlist_files_accept_absolute_and_file_uri_entries() {
    let root = home_root("absolute");
    write_file(&root.join("Music/a b.mp3"), "");
    write_file(&root.join("Music/c.mp3"), "");
    let absolute = root.join("Music/c.mp3");
    let uri = format!("file://{}", root.join("Music/a%20b.mp3").display());
    write_file(
        &root.join("Playlists/mix.m3u8"),
        &format!("{}\n{uri}\n", absolute.display()),
    );

    let members = members_of(&playlist_home(&root), "mix.m3u8");

    assert_eq!(members, vec!["c.mp3", "a b.mp3"]);
}

#[test]
fn playlist_files_skip_entries_whose_file_is_missing() {
    let root = home_root("missing");
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/gone.mp3\n");

    let snapshot = playlist_home(&root).read().unwrap();

    assert_eq!(snapshot.skipped.len(), 1);
    assert_eq!(snapshot.skipped[0].reason, SkipReason::FileNotFound);
}

#[test]
fn playlist_files_skip_copy_protected_purchases_as_protected() {
    let root = home_root("protected");
    write_file(&root.join("Music/old.m4p"), "drm");
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/old.m4p\n");

    let snapshot = playlist_home(&root).read().unwrap();

    assert_eq!(snapshot.skipped[0].reason, SkipReason::Protected);
}

#[test]
fn playlist_files_read_subdirectories_as_folders() {
    let root = home_root("folders");
    write_file(&root.join("Playlists/Sets/Friday.m3u8"), "#EXTM3U\n");

    let snapshot = playlist_home(&root).read().unwrap();

    let folder = snapshot
        .playlists
        .iter()
        .find(|p| p.id.0 == "Sets")
        .unwrap();
    let friday = snapshot
        .playlists
        .iter()
        .find(|p| p.id.0 == "Sets/Friday.m3u8")
        .unwrap();
    assert_eq!(folder.kind, PlaylistKind::Folder);
    assert_eq!(
        (friday.name.as_str(), friday.parent.as_ref()),
        ("Friday", Some(&folder.id))
    );
}

#[test]
fn playlist_files_read_latin1_m3u() {
    let root = home_root("latin1");
    write_file(&root.join("Music/Beyoncé.mp3"), "");
    std::fs::write(root.join("Playlists/old.m3u"), b"../Music/Beyonc\xe9.mp3\n").unwrap();

    let members = members_of(&playlist_home(&root), "old.m3u");

    assert_eq!(members, vec!["Beyoncé.mp3"]);
}

#[test]
fn appending_to_a_playlist_file_keeps_every_existing_line() {
    let root = home_root("append");
    write_file(&root.join("Music/old.mp3"), "");
    write_file(&root.join("Music/new.mp3"), "");
    let existing = "#EXTM3U\n# warmup picks\n#EXTINF:300,Someone - Old\n../Music/old.mp3\n";
    write_file(&root.join("Playlists/flow.m3u8"), existing);
    let mut home = playlist_home(&root);

    home.add_to_playlist(
        &HomePlaylistId("flow.m3u8".into()),
        &HomeTrackId("new.mp3".into()),
    )
    .unwrap();

    let text = std::fs::read_to_string(root.join("Playlists/flow.m3u8")).unwrap();
    assert!(text.starts_with(existing));
    assert!(text.ends_with("#EXTINF:-1,new\n../Music/new.mp3\n"));
}

#[test]
fn appending_keeps_the_absolute_path_style_a_playlist_uses() {
    let root = home_root("append-absolute");
    write_file(&root.join("Music/old.mp3"), "");
    write_file(&root.join("Music/new.mp3"), "");
    let music = std::path::absolute(root.join("Music")).unwrap();
    write_file(
        &root.join("Playlists/flow.m3u8"),
        &format!("{}\n", music.join("old.mp3").display()),
    );
    let mut home = playlist_home(&root);

    home.add_to_playlist(
        &HomePlaylistId("flow.m3u8".into()),
        &HomeTrackId("new.mp3".into()),
    )
    .unwrap();

    let text = std::fs::read_to_string(root.join("Playlists/flow.m3u8")).unwrap();
    assert!(text.ends_with(&format!("{}\n", music.join("new.mp3").display())));
}

#[test]
fn appending_keeps_an_edit_made_after_the_last_read() {
    let root = home_root("append-after-edit");
    write_file(&root.join("Music/a.mp3"), "");
    write_file(&root.join("Music/b.mp3"), "");
    write_file(&root.join("Playlists/flow.m3u8"), "");
    let mut home = playlist_home(&root);
    home.read().unwrap();
    write_file(&root.join("Playlists/flow.m3u8"), "../Music/a.mp3\n");

    home.add_to_playlist(
        &HomePlaylistId("flow.m3u8".into()),
        &HomeTrackId("b.mp3".into()),
    )
    .unwrap();

    assert_eq!(members_of(&home, "flow.m3u8"), vec!["a.mp3", "b.mp3"]);
}

#[test]
fn creating_a_playlist_in_a_folder_writes_an_m3u8_file() {
    let root = home_root("create");
    let mut home = playlist_home(&root);
    let sets = home.create_folder(None, "Sets").unwrap();

    let friday = home.create_playlist(Some(&sets), "Friday").unwrap();

    assert_eq!(friday.0, "Sets/Friday.m3u8");
    assert_eq!(
        std::fs::read_to_string(root.join("Playlists/Sets/Friday.m3u8")).unwrap(),
        "#EXTM3U\n"
    );
}

#[test]
fn a_playlist_file_home_is_blocked_without_its_playlist_directory() {
    let root = home_root("blocked");
    let home = PlaylistFileHome::new(root.join("Music"), root.join("Nowhere"));

    let readiness = home.write_readiness();

    assert!(matches!(readiness, WriteReadiness::Blocked(_)));
}

#[test]
fn appending_to_a_latin1_m3u_is_refused_rather_than_reencoded() {
    let root = home_root("latin1-append");
    write_file(&root.join("Music/new.mp3"), "");
    std::fs::write(root.join("Playlists/old.m3u"), b"../Music/Beyonc\xe9.mp3\n").unwrap();
    let mut home = playlist_home(&root);

    let result = home.add_to_playlist(
        &HomePlaylistId("old.m3u".into()),
        &HomeTrackId("new.mp3".into()),
    );

    assert!(result.is_err());
    assert_eq!(
        std::fs::read(root.join("Playlists/old.m3u")).unwrap(),
        b"../Music/Beyonc\xe9.mp3\n"
    );
}

// ── Writing to the home ─────────────────────────────────────────────────

use curria::catalog::home::{HomeSnapshot, PlaylistNode};
use curria::catalog::write_to_home::{PlaylistWrite, apply};

/// A home whose tree is given and whose writes are only recorded.
struct RecordingHome {
    readiness: WriteReadiness,
    playlists: Vec<PlaylistNode>,
    added: Vec<(String, String)>,
}

impl RecordingHome {
    fn with_playlist(id: &str, kind: PlaylistKind) -> Self {
        Self {
            readiness: WriteReadiness::Ready,
            playlists: vec![PlaylistNode {
                id: HomePlaylistId(id.into()),
                parent: None,
                name: id.into(),
                kind,
                members: Vec::new(),
            }],
            added: Vec::new(),
        }
    }
}

impl HomeLibrary for RecordingHome {
    fn read(&self) -> anyhow::Result<HomeSnapshot> {
        Ok(HomeSnapshot {
            playlists: self.playlists.clone(),
            ..Default::default()
        })
    }
    fn write_readiness(&self) -> WriteReadiness {
        self.readiness.clone()
    }
    fn back_up(&self) -> anyhow::Result<Option<PathBuf>> {
        Ok(Some(PathBuf::from("/backups/library.db")))
    }
    fn add_to_playlist(
        &mut self,
        playlist: &HomePlaylistId,
        track: &HomeTrackId,
    ) -> anyhow::Result<()> {
        self.added.push((playlist.0.clone(), track.0.clone()));
        Ok(())
    }
    fn create_playlist(
        &mut self,
        _: Option<&HomePlaylistId>,
        name: &str,
    ) -> anyhow::Result<HomePlaylistId> {
        Ok(HomePlaylistId(name.into()))
    }
    fn create_folder(
        &mut self,
        _: Option<&HomePlaylistId>,
        name: &str,
    ) -> anyhow::Result<HomePlaylistId> {
        Ok(HomePlaylistId(name.into()))
    }
}

fn add(playlist: &str, track: &str) -> PlaylistWrite {
    PlaylistWrite::AddTrack {
        playlist: HomePlaylistId(playlist.into()),
        track: HomeTrackId(track.into()),
    }
}

#[test]
fn a_write_batch_backs_up_the_home_before_writing() {
    let mut home = RecordingHome::with_playlist("flow", PlaylistKind::Playlist);

    let report = apply(&mut home, &[add("flow", "t1"), add("flow", "t2")]).unwrap();

    assert_eq!(report.backup, Some(PathBuf::from("/backups/library.db")));
    assert_eq!(
        home.added,
        vec![("flow".into(), "t1".into()), ("flow".into(), "t2".into())]
    );
}

#[test]
fn a_batch_adding_to_a_smart_playlist_writes_nothing() {
    let mut home = RecordingHome::with_playlist("rules", PlaylistKind::Smart);
    home.playlists.push(
        RecordingHome::with_playlist("flow", PlaylistKind::Playlist)
            .playlists
            .remove(0),
    );

    let result = apply(&mut home, &[add("flow", "t1"), add("rules", "t2")]);

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("smart playlists are rule-based")
    );
    assert!(home.added.is_empty());
}

#[test]
fn a_blocked_home_refuses_a_batch() {
    let mut home = RecordingHome::with_playlist("flow", PlaylistKind::Playlist);
    home.readiness = WriteReadiness::Blocked("Close Rekordbox".into());

    let result = apply(&mut home, &[add("flow", "t1")]);

    assert!(result.unwrap_err().to_string().contains("Close Rekordbox"));
    assert!(home.added.is_empty());
}

// ── Rekordbox home ──────────────────────────────────────────────────────

#[cfg(feature = "rekordbox")]
mod rekordbox_home {
    use super::*;
    use curria::HomeChange;
    use curria::catalog::home::rekordbox::RekordboxHome;
    use rbox::masterdb::MasterDb;

    /// A private copy of a fixture library, with every collection track
    /// relocated to an empty file so it counts as local.
    fn fixture_library(version: &str, name: &str) -> (PathBuf, PathBuf) {
        let root = home_root(&format!("rekordbox-{version}-{name}"));
        let library_dir = root.join("rekordbox");
        std::fs::create_dir_all(&library_dir).unwrap();
        for file in ["master.db", "masterPlaylists6.xml"] {
            std::fs::copy(
                format!("tests/fixtures/rekordbox/{version}/{file}"),
                library_dir.join(file),
            )
            .unwrap();
        }
        relocate_collection(&library_dir.join("master.db"), &root.join("Music"));
        (library_dir.join("master.db"), root.join("backups"))
    }

    fn relocate_collection(master_db: &Path, music_dir: &Path) {
        let db = MasterDb::new(master_db).unwrap();
        for mut content in db.get_contents().unwrap() {
            let original = content.folder_path.clone().unwrap_or_default();
            if original.contains("Sampler") {
                continue;
            }
            let file = music_dir.join(format!("{}.mp3", content.id));
            std::fs::write(&file, "").unwrap();
            content.folder_path = Some(file.to_string_lossy().into_owned());
            db.update_content(&content).unwrap();
        }
    }

    fn playlist<'a>(snapshot: &'a HomeSnapshot, name: &str) -> &'a PlaylistNode {
        snapshot.playlists.iter().find(|p| p.name == name).unwrap()
    }

    #[test]
    fn rekordbox_reads_folders_and_their_playlists() {
        let (master_db, backups) = fixture_library("v6", "tree");

        let snapshot = RekordboxHome::open(&master_db, &backups)
            .unwrap()
            .read()
            .unwrap();

        let folder = playlist(&snapshot, "Folder");
        let sub = playlist(&snapshot, "Sub Playlist");
        assert_eq!(folder.kind, PlaylistKind::Folder);
        assert_eq!(
            (sub.kind, sub.parent.as_ref(), sub.members.len()),
            (PlaylistKind::Playlist, Some(&folder.id), 2)
        );
    }

    #[test]
    fn rekordbox_leaves_sampler_presets_out_of_the_collection() {
        let (master_db, backups) = fixture_library("v7", "sampler");

        let snapshot = RekordboxHome::open(&master_db, &backups)
            .unwrap()
            .read()
            .unwrap();

        assert!(
            snapshot
                .tracks
                .iter()
                .all(|t| !t.metadata.path.contains("Sampler"))
        );
        assert!(!snapshot.tracks.is_empty());
    }

    #[test]
    fn rekordbox_tracks_without_a_local_file_are_skipped() {
        let root = home_root("rekordbox-missing");
        std::fs::copy(
            "tests/fixtures/rekordbox/v6/master.db",
            root.join("master.db"),
        )
        .unwrap();

        let snapshot = RekordboxHome::open(&root.join("master.db"), &root.join("backups"))
            .unwrap()
            .read()
            .unwrap();

        assert!(snapshot.tracks.is_empty());
        assert!(
            snapshot
                .skipped
                .iter()
                .all(|s| s.reason == SkipReason::FileNotFound)
        );
    }

    #[test]
    fn rekordbox_genre_comes_from_the_file_when_the_database_is_older() {
        use lofty::config::WriteOptions;
        use lofty::file::AudioFile;
        use lofty::file::TaggedFileExt;
        use lofty::tag::Accessor;
        let (master_db, backups) = fixture_library("v6", "stale-genre");
        let file = master_db
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("Music/253529738.mp3");
        std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
        let mut tagged = lofty::read_from_path(&file).unwrap();
        tagged
            .primary_tag_mut()
            .unwrap()
            .set_genre("House; FLOWING".into());
        tagged.save_to_path(&file, WriteOptions::default()).unwrap();
        MasterDb::new(&master_db)
            .unwrap()
            .update_content_genre("253529738", "House")
            .unwrap();

        let snapshot = RekordboxHome::open(&master_db, &backups)
            .unwrap()
            .read()
            .unwrap();

        let track = snapshot
            .tracks
            .iter()
            .find(|t| t.id.0 == "253529738")
            .unwrap();
        assert_eq!(track.metadata.genre.as_deref(), Some("House; FLOWING"));
    }

    #[test]
    fn rekordbox_tracks_are_identified_by_content_id() {
        let (master_db, backups) = fixture_library("v6", "content-id");

        let snapshot = RekordboxHome::open(&master_db, &backups)
            .unwrap()
            .read()
            .unwrap();

        let track = snapshot
            .tracks
            .iter()
            .find(|t| t.id.0 == "253529738")
            .unwrap();
        assert!(track.metadata.path.ends_with("253529738.mp3"));
    }

    #[test]
    fn adding_to_a_rekordbox_playlist_appends_at_the_end() {
        let (master_db, backups) = fixture_library("v7", "append");
        let mut home = RekordboxHome::open(&master_db, &backups).unwrap();
        let cues = playlist(&home.read().unwrap(), "CUE Analysis Playlist")
            .id
            .clone();
        let (first, second) = (
            HomeTrackId("73030455".into()),
            HomeTrackId("229237539".into()),
        );

        home.add_to_playlist(&cues, &first).unwrap();
        home.add_to_playlist(&cues, &second).unwrap();

        let members = playlist(&home.read().unwrap(), "CUE Analysis Playlist")
            .members
            .clone();
        assert_eq!(members, vec![first, second]);
    }

    #[test]
    fn rekordbox_v6_sampler_presets_are_left_out_too() {
        let (master_db, backups) = fixture_library("v6", "sampler");

        let snapshot = RekordboxHome::open(&master_db, &backups)
            .unwrap()
            .read()
            .unwrap();

        assert_eq!(snapshot.tracks.len(), 2);
        assert!(snapshot.skipped.is_empty());
    }

    #[test]
    fn creating_a_rekordbox_playlist_in_a_folder_shows_in_the_tree() {
        let (master_db, backups) = fixture_library("v7", "create");
        let mut home = RekordboxHome::open(&master_db, &backups).unwrap();
        let curria = home.create_folder(None, "Curria").unwrap();

        home.create_playlist(Some(&curria), "flow").unwrap();

        let flow = playlist(&home.read().unwrap(), "flow").clone();
        assert_eq!(
            (flow.kind, flow.parent),
            (PlaylistKind::Playlist, Some(curria))
        );
    }

    #[test]
    fn rekordbox_backups_keep_the_ten_most_recent() {
        let (master_db, backups) = fixture_library("v7", "backups");
        let home = RekordboxHome::open(&master_db, &backups).unwrap();

        for _ in 0..12 {
            home.back_up().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 10);
    }

    #[test]
    fn a_track_written_to_a_rekordbox_training_playlist_is_seeded_on_sync() {
        let (master_db, backups) = fixture_library("v7", "round-trip");
        let library = rekordbox_library(&master_db, &backups);
        let cues = library
            .list_home_playlists()
            .find("CUE Analysis Playlist")
            .unwrap()
            .id;
        library
            .mark_training_playlist()
            .run(&cues, Some("flow"), None)
            .unwrap();

        let report = library
            .write_to_home()
            .run(&[PlaylistWrite::AddTrack {
                playlist: cues,
                track: HomeTrackId("73030455".into()),
            }])
            .unwrap();
        library.sync().run().unwrap();

        assert!(report.backup.is_some_and(|b| b.exists()));
        let track = library
            .catalog()
            .track_id_for_home_id("73030455")
            .unwrap()
            .unwrap();
        assert_eq!(
            library.catalog().labels_for(track).unwrap()[0].fit,
            Some(fit(4))
        );
    }

    fn rekordbox_library(master_db: &Path, backups: &Path) -> Library {
        let library = test_library();
        let location = HomeLocation::Rekordbox {
            master_db: master_db.into(),
            backup_dir: backups.into(),
        };
        library.choose_home().run(&location).unwrap();
        library.sync().run().unwrap();
        library
    }

    /// Give the first `count` tracks a real file whose genre is `genre`.
    fn give_files_the_genre(master_db: &Path, count: usize, genre: &str) -> Vec<String> {
        use curria::catalog::home::file_genre::write_file_genre;
        let db = MasterDb::new(master_db).unwrap();
        let mut contents = db.get_contents().unwrap();
        contents.retain(|content| {
            let path = content.folder_path.clone().unwrap_or_default();
            content.rb_local_deleted == 0 && path.ends_with(&format!("{}.mp3", content.id))
        });
        contents
            .iter()
            .take(count)
            .map(|content| {
                let file = PathBuf::from(content.folder_path.clone().unwrap());
                std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
                write_file_genre(&file, genre).unwrap();
                content.id.clone()
            })
            .collect()
    }

    /// A third song, at a path ending in its content ID like the others.
    fn add_a_song(master_db: &Path) {
        let db = MasterDb::new(master_db).unwrap();
        let music = master_db.parent().unwrap().parent().unwrap().join("Music");
        let draft = music.join("draft.mp3");
        std::fs::copy("tests/fixtures/audio/tone.mp3", &draft).unwrap();
        let mut content = db.create_content(&draft).unwrap();
        let file = music.join(format!("{}.mp3", content.id));
        std::fs::rename(&draft, &file).unwrap();
        content.folder_path = Some(file.to_string_lossy().into_owned());
        db.update_content(&content).unwrap();
    }

    fn home_genre(master_db: &Path, id: &str) -> Option<String> {
        let db = MasterDb::new(master_db).unwrap();
        let content = db.get_content_by_id(id).unwrap().unwrap();
        let genre_id = content.genre_id?;
        Some(db.get_genre_by_id(&genre_id).unwrap()?.name)
    }

    #[test]
    fn genre_differences_wait_and_the_home_is_unchanged() {
        let (master_db, backups) = fixture_library("v6", "genre-waits");
        add_a_song(&master_db);
        let library = rekordbox_library(&master_db, &backups);
        let songs = give_files_the_genre(&master_db, 3, "Tribal");
        let before: Vec<_> = songs.iter().map(|id| home_genre(&master_db, id)).collect();

        let report = library.sync().run().unwrap();

        let after: Vec<_> = songs.iter().map(|id| home_genre(&master_db, id)).collect();
        assert_eq!(after, before);
        assert_eq!(report.genre_changes_waiting, 3);
        let waiting = library.waiting_changes().list().unwrap();
        let genres: Vec<_> = waiting
            .iter()
            .map(|change| match &change.change {
                HomeChange::SetGenre { genre, .. } => genre.as_str(),
                other => panic!("unexpected change {other:?}"),
            })
            .collect();
        assert_eq!(genres, ["Tribal", "Tribal", "Tribal"]);
    }

    #[test]
    fn a_second_sync_does_not_queue_the_same_genre_again() {
        let (master_db, backups) = fixture_library("v6", "genre-once");
        let library = rekordbox_library(&master_db, &backups);
        give_files_the_genre(&master_db, 2, "Tribal");
        library.sync().run().unwrap();

        library.sync().run().unwrap();

        assert_eq!(library.waiting_changes().list().unwrap().len(), 2);
    }

    #[test]
    fn an_approved_genre_change_is_written_to_rekordbox() {
        let (master_db, backups) = fixture_library("v6", "genre-write");
        let library = rekordbox_library(&master_db, &backups);
        let songs = give_files_the_genre(&master_db, 1, "Tribal");
        library.sync().run().unwrap();
        let waiting = library.waiting_changes().list().unwrap();

        let report = library.approve_changes().run(&[waiting[0].id]).unwrap();

        assert_eq!(home_genre(&master_db, &songs[0]).as_deref(), Some("Tribal"));
        assert!(report.backup.is_some_and(|backup| backup.exists()));
        assert_eq!(library.waiting_changes().list().unwrap(), []);
    }

    #[test]
    fn a_skipped_playlist_is_dropped_and_the_genre_changes_are_written() {
        let (master_db, backups) = fixture_library("v6", "skip-one");
        add_a_song(&master_db);
        let library = rekordbox_library(&master_db, &backups);
        let songs = give_files_the_genre(&master_db, 3, "Tribal");
        library.sync().run().unwrap();
        let waiting = library.waiting_changes();
        let playlist = waiting
            .queue(&HomeChange::CreatePlaylist {
                name: "Sunday Wave".into(),
                songs: vec![],
            })
            .unwrap();
        waiting.discard(playlist).unwrap();
        let rest: Vec<_> = waiting.list().unwrap().iter().map(|c| c.id).collect();

        library.approve_changes().run(&rest).unwrap();

        let genres: Vec<_> = songs.iter().map(|id| home_genre(&master_db, id)).collect();
        assert_eq!(genres, vec![Some("Tribal".to_string()); 3]);
        let snapshot = RekordboxHome::open(&master_db, &backups)
            .unwrap()
            .read()
            .unwrap();
        assert!(snapshot.playlists.iter().all(|p| p.name != "Sunday Wave"));
        assert_eq!(library.waiting_changes().list().unwrap(), []);
    }

    #[test]
    fn a_file_relocated_in_rekordbox_keeps_its_catalog_track() {
        let (master_db, backups) = fixture_library("v6", "relocate");
        let library = rekordbox_library(&master_db, &backups);
        let id = library
            .catalog()
            .track_id_for_home_id("253529738")
            .unwrap()
            .unwrap();
        let moved = master_db.parent().unwrap().join("moved.mp3");
        std::fs::write(&moved, "").unwrap();
        let db = MasterDb::new(&master_db).unwrap();
        let mut content = db.get_content_by_id("253529738").unwrap().unwrap();
        content.folder_path = Some(moved.to_string_lossy().into_owned());
        db.update_content(&content).unwrap();

        let report = library.sync().run().unwrap();

        assert_eq!(report.added, 0);
        assert!(
            library
                .catalog()
                .track(id)
                .unwrap()
                .unwrap()
                .source
                .path
                .ends_with("moved.mp3")
        );
    }

    #[test]
    fn renaming_a_training_playlist_in_rekordbox_keeps_its_label() {
        let (master_db, backups) = fixture_library("v6", "rename");
        let library = rekordbox_library(&master_db, &backups);
        let snapshot = RekordboxHome::open(&master_db, &backups)
            .unwrap()
            .read()
            .unwrap();
        let sub = playlist(&snapshot, "Sub Playlist").id.clone();
        library
            .mark_training_playlist()
            .run(&sub, Some("flow"), None)
            .unwrap();
        library.sync().run().unwrap();
        MasterDb::new(&master_db)
            .unwrap()
            .rename_playlist(&sub.0, "Flow ✓".into())
            .unwrap();

        let report = library.sync().run().unwrap();

        assert_eq!(
            (
                report.training[0].label.as_str(),
                report.training[0].changed()
            ),
            ("flow", false)
        );
    }
}

// ── Sync ────────────────────────────────────────────────────────────────

use curria::catalog::home::HomeLocation;
use curria::catalog::mark_training_playlist::{ExistingExamples, MarkOutcome};

fn playlist_location(root: &Path) -> HomeLocation {
    HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    }
}

/// A library whose home is a playlist-file home at `root`.
fn library_at_home(root: &Path) -> Library {
    let library = test_library();
    library.choose_home().run(&playlist_location(root)).unwrap();
    library
}

fn catalog_id(library: &Library, home_id: &str) -> TrackId {
    library
        .catalog()
        .track_id_for_home_id(home_id)
        .unwrap()
        .unwrap()
}

fn fit_of(library: &Library, home_id: &str, label: &str) -> Option<u8> {
    let id = catalog_id(library, home_id);
    let labels = library.catalog().labels_for(id).unwrap();
    labels
        .into_iter()
        .find(|l| l.name == label)
        .and_then(|l| l.fit.map(Fit::value))
}

fn mark(library: &Library, playlist: &str) -> MarkOutcome {
    library
        .mark_training_playlist()
        .run(&HomePlaylistId(playlist.into()), None, None)
        .unwrap()
}

#[test]
fn sync_without_a_home_fails_and_changes_nothing() {
    let library = test_library();

    let result = library.sync().run();

    assert!(
        result
            .unwrap_err()
            .to_string()
            .contains("No home library or folder")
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

// ── Training playlists ──────────────────────────────────────────────────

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

// ── Listing playlists and folder buckets ────────────────────────────────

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

// ── End to end ──────────────────────────────────────────────────────────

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

// ── Traktor home ────────────────────────────────────────────────────────

#[cfg(feature = "traktor")]
mod traktor_home {
    use super::*;
    use curria::catalog::home::traktor::TraktorHome;
    use curria::catalog::home::traktor::location::TraktorLocation;

    /// The fixture's music directory, as Traktor writes it.
    const FIXTURE_DIR: &str = "/:Users/:dj/:Music/:";

    /// A private copy of the fixture collection whose music directory is a
    /// temporary one holding every track but `missing.mp3`.
    fn fixture_collection(name: &str) -> (PathBuf, PathBuf) {
        let root = home_root(&format!("traktor-{name}"));
        let music = root.join("Music");
        std::fs::create_dir_all(music.join("Ambient")).unwrap();
        for file in ["a.mp3", "b.mp3", "Ambient/c.flac"] {
            std::fs::write(music.join(file), "").unwrap();
        }
        let music_dir =
            TraktorLocation::from_path(&music.join("x").to_string_lossy(), "Macintosh HD").dir;
        let nml = std::fs::read_to_string("tests/fixtures/traktor/collection.nml")
            .unwrap()
            .replace(FIXTURE_DIR, &music_dir);
        let collection = root.join("collection.nml");
        std::fs::write(&collection, nml).unwrap();
        (collection, root.join("backups"))
    }

    fn key_of(collection: &Path, file: &str) -> HomeTrackId {
        let music = collection.parent().unwrap().join("Music").join(file);
        HomeTrackId(TraktorLocation::from_path(&music.to_string_lossy(), "Macintosh HD").key())
    }

    fn playlist<'a>(snapshot: &'a HomeSnapshot, name: &str) -> &'a PlaylistNode {
        snapshot.playlists.iter().find(|p| p.name == name).unwrap()
    }

    /// Everything but the `PLAYLISTS` section.
    fn outside_playlists(collection: &Path) -> (String, String) {
        let text = std::fs::read_to_string(collection).unwrap();
        let start = text.find("<PLAYLISTS>").unwrap();
        let end = text.find("</PLAYLISTS>").unwrap() + "</PLAYLISTS>".len();
        (text[..start].to_string(), text[end..].to_string())
    }

    #[test]
    fn traktor_reads_local_tracks_by_location_key() {
        let (collection, backups) = fixture_collection("tracks");

        let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

        let mut ids: Vec<HomeTrackId> = snapshot.tracks.iter().map(|t| t.id.clone()).collect();
        ids.sort();
        assert_eq!(
            ids,
            vec![
                key_of(&collection, "Ambient/c.flac"),
                key_of(&collection, "a.mp3"),
                key_of(&collection, "b.mp3"),
            ]
        );
    }

    #[test]
    fn traktor_streaming_and_missing_tracks_are_skipped() {
        let (collection, backups) = fixture_collection("skipped");

        let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

        let reasons: Vec<&SkipReason> = snapshot.skipped.iter().map(|s| &s.reason).collect();
        assert_eq!(
            reasons,
            vec![&SkipReason::FileNotFound, &SkipReason::CloudOnly]
        );
    }

    #[test]
    fn traktor_reads_metadata_from_the_collection() {
        let (collection, backups) = fixture_collection("metadata");

        let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

        let a = &snapshot.tracks[0].metadata;
        assert_eq!(
            (
                a.title.as_deref(),
                a.genre.as_deref(),
                a.bpm,
                a.rating,
                a.year
            ),
            (
                Some("Waves & Shores"),
                Some("Downtempo"),
                Some(96.0),
                Some(4),
                Some(2019)
            )
        );
    }

    #[test]
    fn traktor_reads_the_folder_playlist_and_smart_tree() {
        let (collection, backups) = fixture_collection("tree");

        let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

        let sets = playlist(&snapshot, "Sets");
        let peak = playlist(&snapshot, "Peak");
        let fast = playlist(&snapshot, "Fast");
        assert_eq!(
            (sets.kind, sets.id.0.as_str()),
            (PlaylistKind::Folder, "$ROOT/Sets")
        );
        assert_eq!(
            (peak.kind, peak.parent.as_ref(), peak.members.clone()),
            (
                PlaylistKind::Playlist,
                Some(&sets.id),
                vec![key_of(&collection, "b.mp3")]
            )
        );
        assert_eq!(
            (fast.kind, fast.parent.as_ref()),
            (PlaylistKind::Smart, None)
        );
    }

    #[test]
    fn traktor_playlist_members_leave_out_missing_tracks() {
        let (collection, backups) = fixture_collection("members");

        let snapshot = TraktorHome::new(&collection, &backups).read().unwrap();

        assert_eq!(
            playlist(&snapshot, "Warmup").members,
            vec![
                key_of(&collection, "a.mp3"),
                key_of(&collection, "Ambient/c.flac")
            ]
        );
    }

    #[test]
    fn adding_to_a_traktor_playlist_appends_and_keeps_the_rest_of_the_file() {
        let (collection, backups) = fixture_collection("append");
        let mut home = TraktorHome::new(&collection, &backups);
        let before = outside_playlists(&collection);
        let peak = playlist(&home.read().unwrap(), "Peak").id.clone();

        home.add_to_playlist(&peak, &key_of(&collection, "a.mp3"))
            .unwrap();

        assert_eq!(
            playlist(&home.read().unwrap(), "Peak").members,
            vec![key_of(&collection, "b.mp3"), key_of(&collection, "a.mp3")]
        );
        assert_eq!(outside_playlists(&collection), before);
    }

    #[test]
    fn setting_a_traktor_genre_changes_nothing_else_in_the_collection() {
        let (collection, backups) = fixture_collection("genre");
        let before = std::fs::read_to_string(&collection).unwrap();
        let mut home = TraktorHome::new(&collection, &backups);

        home.set_genre(&key_of(&collection, "a.mp3"), "Downtempo; FLOWING")
            .unwrap();

        let after = std::fs::read_to_string(&collection).unwrap();
        let expected = before.replacen("GENRE=\"Downtempo\"", "GENRE=\"Downtempo; FLOWING\"", 1);
        assert_eq!(after, expected);
    }

    #[test]
    fn a_traktor_genre_difference_waits_and_is_written_once_approved() {
        use curria::catalog::home::file_genre::write_file_genre;
        let (collection, backups) = fixture_collection("genre-approval");
        let file = collection.parent().unwrap().join("Music/a.mp3");
        std::fs::copy("tests/fixtures/audio/tone.mp3", &file).unwrap();
        write_file_genre(&file, "Downtempo; FLOWING").unwrap();
        let library = test_library();
        let location = HomeLocation::Traktor {
            collection_nml: collection.clone(),
            backup_dir: backups.clone(),
        };
        library.choose_home().run(&location).unwrap();
        library.sync().run().unwrap();
        let waiting = library.waiting_changes().list().unwrap();
        let unchanged = std::fs::read_to_string(&collection).unwrap();

        library.approve_changes().run(&[waiting[0].id]).unwrap();

        assert_eq!(waiting.len(), 1);
        assert!(unchanged.contains("GENRE=\"Downtempo\""));
        let genre = TraktorHome::new(&collection, &backups)
            .read()
            .unwrap()
            .tracks[0]
            .metadata
            .home_genre
            .clone();
        assert_eq!(genre.as_deref(), Some("Downtempo; FLOWING"));
    }

    #[test]
    fn adding_to_a_traktor_playlist_recounts_its_entries() {
        let (collection, backups) = fixture_collection("entries");
        let mut home = TraktorHome::new(&collection, &backups);
        let peak = playlist(&home.read().unwrap(), "Peak").id.clone();

        home.add_to_playlist(&peak, &key_of(&collection, "a.mp3"))
            .unwrap();

        let text = std::fs::read_to_string(&collection).unwrap();
        assert!(text.contains(&format!("ENTRIES=\"2\" TYPE=\"LIST\" UUID=\"{}\"", peak.0)));
    }

    #[test]
    fn a_track_not_in_the_traktor_collection_is_refused() {
        let (collection, backups) = fixture_collection("unknown");
        let mut home = TraktorHome::new(&collection, &backups);
        let before = std::fs::read(&collection).unwrap();
        let peak = playlist(&home.read().unwrap(), "Peak").id.clone();

        let added = home.add_to_playlist(&peak, &key_of(&collection, "missing.mp3"));

        assert!(added.is_err());
        assert_eq!(std::fs::read(&collection).unwrap(), before);
    }

    #[test]
    fn creating_a_traktor_playlist_in_a_folder_shows_it_empty_there() {
        let (collection, backups) = fixture_collection("create");
        let mut home = TraktorHome::new(&collection, &backups);
        let before = outside_playlists(&collection);
        let sets = HomePlaylistId("$ROOT/Sets".into());

        let friday = home.create_playlist(Some(&sets), "Friday").unwrap();

        let node = playlist(&home.read().unwrap(), "Friday").clone();
        assert_eq!(
            (node.id, node.kind, node.parent, node.members),
            (friday, PlaylistKind::Playlist, Some(sets), vec![])
        );
        assert_eq!(outside_playlists(&collection), before);
    }

    #[test]
    fn creating_a_traktor_folder_then_a_playlist_of_tracks_in_it() {
        let (collection, backups) = fixture_collection("folder");
        let mut home = TraktorHome::new(&collection, &backups);
        let tracks = [key_of(&collection, "b.mp3"), key_of(&collection, "a.mp3")];

        let curria = home.create_folder(None, "Curria").unwrap();
        home.create_playlist_of(Some(&curria), "flow", &tracks)
            .unwrap();

        let flow = playlist(&home.read().unwrap(), "flow").clone();
        assert_eq!((flow.parent, flow.members), (Some(curria), tracks.to_vec()));
    }

    #[test]
    fn a_failed_traktor_write_leaves_the_collection_as_it_was() {
        let (collection, backups) = fixture_collection("interrupted");
        let mut home = TraktorHome::new(&collection, &backups);
        let before = std::fs::read(&collection).unwrap();
        std::fs::create_dir(collection.with_file_name("collection.nml.curria-tmp")).unwrap();

        let created = home.create_playlist(None, "Friday");

        assert!(created.is_err());
        assert_eq!(std::fs::read(&collection).unwrap(), before);
    }

    #[test]
    fn traktor_backups_keep_the_ten_most_recent() {
        let (collection, backups) = fixture_collection("backups");
        let home = TraktorHome::new(&collection, &backups);

        for _ in 0..12 {
            home.back_up().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }

        assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 10);
    }
}

// ── Genre tokens on sync ────────────────────────────────────────────────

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

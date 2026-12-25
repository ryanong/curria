//! Changes to the home that wait for approval, and writing them once approved.

// Its homes are folders of playlist files.
#![cfg(feature = "playlist-files")]

use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use curria::catalog::TrackId;
use curria::catalog::home::playlist_files::PlaylistFileHome;
use curria::catalog::home::{HomeLibrary, HomeSnapshot};
use curria::{
    ChangeId, ExistingExamples, HomeChange, HomeLocation, HomePlaylistId, HomeTrackId, Library,
    MarkOutcome, PlaylistWrite, WriteReadiness,
};

fn temp_path(name: &str) -> PathBuf {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("curria-waiting-{name}-{unique}"))
}

/// A synced home of songs `a`..`d` and an empty playlist called Friday.
fn library_at_home(name: &str) -> (PathBuf, Library) {
    let root = temp_path(name);
    for folder in ["Music", "Playlists"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    for song in ["a", "b", "c", "d"] {
        std::fs::write(root.join(format!("Music/{song}.mp3")), "").unwrap();
    }
    std::fs::write(root.join("Playlists/Friday.m3u8"), "#EXTM3U\n").unwrap();
    let library = Library::in_memory().unwrap();
    let home = HomeLocation::PlaylistFiles {
        music_dir: root.join("Music"),
        playlist_dir: root.join("Playlists"),
    };
    library.choose_home().run(&home).unwrap();
    library.sync().run().unwrap();
    (root, library)
}

fn songs(library: &Library, names: &[&str]) -> Vec<TrackId> {
    names
        .iter()
        .map(|name| {
            let home_id = format!("{name}.mp3");
            let track = library.catalog().track_id_for_home_id(&home_id).unwrap();
            track.unwrap()
        })
        .collect()
}

fn create(name: &str, songs: Vec<TrackId>) -> HomeChange {
    HomeChange::CreatePlaylist {
        name: name.into(),
        songs,
    }
}

fn add_to(playlist: &str, songs: Vec<TrackId>) -> HomeChange {
    HomeChange::AddToPlaylist {
        playlist: HomePlaylistId(format!("{playlist}.m3u8")),
        name: playlist.into(),
        songs,
    }
}

fn members(root: &Path, playlist: &str) -> Vec<String> {
    let home = PlaylistFileHome::new(root.join("Music"), root.join("Playlists"));
    let snapshot = home.read().unwrap();
    let node = snapshot.playlists.iter().find(|p| p.name == playlist);
    let members = &node.expect("no such playlist").members;
    members.iter().map(|member| member.0.clone()).collect()
}

/// A home that cannot be written, or fails after some songs.
struct FaultyHome {
    readiness: WriteReadiness,
    takes: usize,
    snapshot: HomeSnapshot,
}

impl FaultyHome {
    fn holding(root: &Path) -> Self {
        let home = PlaylistFileHome::new(root.join("Music"), root.join("Playlists"));
        Self {
            readiness: WriteReadiness::Ready,
            takes: usize::MAX,
            snapshot: home.read().unwrap(),
        }
    }
}

impl HomeLibrary for FaultyHome {
    fn read(&self) -> Result<HomeSnapshot> {
        Ok(self.snapshot.clone())
    }

    fn write_readiness(&self) -> WriteReadiness {
        self.readiness.clone()
    }

    fn back_up(&self) -> Result<Option<PathBuf>> {
        Ok(None)
    }

    fn add_to_playlist(&mut self, _: &HomePlaylistId, _: &HomeTrackId) -> Result<()> {
        if self.takes == 0 {
            bail!("the disk is full");
        }
        self.takes -= 1;
        Ok(())
    }

    fn create_playlist(
        &mut self,
        _: Option<&HomePlaylistId>,
        name: &str,
    ) -> Result<HomePlaylistId> {
        Ok(HomePlaylistId(name.into()))
    }

    fn create_folder(&mut self, _: Option<&HomePlaylistId>, name: &str) -> Result<HomePlaylistId> {
        Ok(HomePlaylistId(name.into()))
    }
}

// ── Waiting ─────────────────────────────────────────────────────────────

#[test]
fn a_waiting_change_survives_closing_and_opening_the_library() {
    let path = temp_path("reopen").with_extension("db");
    let change = create("Friday", vec![TrackId(2), TrackId(1)]);
    let library = Library::open_with(&path, Default::default()).unwrap();
    library.waiting_changes().queue(&change).unwrap();
    drop(library);

    let reopened = Library::open_with(&path, Default::default()).unwrap();

    let waiting = reopened.waiting_changes().list().unwrap();
    assert_eq!(waiting.len(), 1);
    assert_eq!(waiting[0].change, change);
}

#[test]
fn a_waiting_change_is_not_in_the_home() {
    let (root, library) = library_at_home("not-written");

    library
        .waiting_changes()
        .queue(&create("Warm-up", vec![]))
        .unwrap();

    assert!(!root.join("Playlists/Warm-up.m3u8").exists());
}

#[test]
fn a_discarded_change_is_forgotten() {
    let library = Library::in_memory().unwrap();
    let id = library
        .waiting_changes()
        .queue(&create("Warm-up", vec![]))
        .unwrap();

    library.waiting_changes().discard(id).unwrap();

    assert_eq!(library.waiting_changes().list().unwrap(), []);
}

// ── Writing a playlist with its songs ───────────────────────────────────

#[test]
fn a_new_playlist_of_files_has_its_songs_in_order() {
    let (root, library) = library_at_home("in-order");

    let report = library
        .write_to_home()
        .run(&[PlaylistWrite::CreatePlaylistOf {
            parent: None,
            name: "Set".into(),
            tracks: ["c.mp3", "a.mp3", "gone.mp3", "b.mp3"]
                .map(|id| HomeTrackId(id.into()))
                .to_vec(),
        }])
        .unwrap();

    assert_eq!(members(&root, "Set"), ["c.mp3", "a.mp3", "b.mp3"]);
    assert_eq!(report.left_out, [HomeTrackId("gone.mp3".into())]);
}

#[cfg(feature = "rekordbox")]
#[test]
fn a_new_rekordbox_playlist_has_its_songs_in_order() {
    use curria::catalog::home::rekordbox::RekordboxHome;
    use rbox::masterdb::MasterDb;

    let root = temp_path("rekordbox");
    std::fs::create_dir_all(&root).unwrap();
    for file in ["master.db", "masterPlaylists6.xml"] {
        let fixture = format!("tests/fixtures/rekordbox/v7/{file}");
        std::fs::copy(fixture, root.join(file)).unwrap();
    }
    let master_db = root.join("master.db");
    let db = MasterDb::new(&master_db).unwrap();
    let tracks = ["229237539", "73030455"];
    for id in tracks {
        let file = root.join(format!("{id}.mp3"));
        std::fs::write(&file, "").unwrap();
        let mut content = db.get_content_by_id(id).unwrap().unwrap();
        content.folder_path = Some(file.to_string_lossy().into_owned());
        db.update_content(&content).unwrap();
    }
    let mut home = RekordboxHome::open(&master_db, &root.join("backups")).unwrap();
    let wanted = tracks.map(|id| HomeTrackId(id.into()));

    let created = home.create_playlist_of(None, "Set", &wanted).unwrap();

    let snapshot = home.read().unwrap();
    let playlist = snapshot.playlists.iter().find(|p| p.id == created).unwrap();
    assert_eq!(playlist.name, "Set");
    assert_eq!(playlist.members, wanted);
}

// ── Approving ───────────────────────────────────────────────────────────

#[test]
fn an_approved_playlist_is_written_and_leaves_the_list() {
    let (root, library) = library_at_home("approve");
    let change = create("Set", songs(&library, &["b", "d", "a"]));
    let id = library.waiting_changes().queue(&change).unwrap();

    library.approve_changes().run(&[id]).unwrap();

    assert_eq!(members(&root, "Set"), ["b.mp3", "d.mp3", "a.mp3"]);
    assert_eq!(library.waiting_changes().list().unwrap(), []);
}

#[test]
fn only_the_chosen_changes_are_written() {
    let (root, library) = library_at_home("chosen");
    let waiting = library.waiting_changes();
    let chosen = waiting.queue(&create("Chosen", vec![])).unwrap();
    waiting.queue(&create("Other", vec![])).unwrap();

    library.approve_changes().run(&[chosen]).unwrap();

    assert!(root.join("Playlists/Chosen.m3u8").exists());
    assert!(!root.join("Playlists/Other.m3u8").exists());
    assert_eq!(library.waiting_changes().list().unwrap().len(), 1);
}

#[test]
fn a_song_the_home_no_longer_has_is_left_out_and_named() {
    let (root, library) = library_at_home("left-out");
    let change = create("Set", songs(&library, &["a", "b", "c"]));
    let id = library.waiting_changes().queue(&change).unwrap();
    std::fs::remove_file(root.join("Music/b.mp3")).unwrap();

    let report = library.approve_changes().run(&[id]).unwrap();

    assert_eq!(members(&root, "Set"), ["a.mp3", "c.mp3"]);
    assert_eq!(report.written[0].left_out.len(), 1);
    assert!(report.written[0].left_out[0].contains('b'));
}

#[test]
fn a_song_only_in_a_watched_folder_is_left_out_and_named() {
    let (root, library) = library_at_home("folder-song");
    let promos = root.join("Promos");
    std::fs::create_dir_all(&promos).unwrap();
    std::fs::write(promos.join("promo.mp3"), "").unwrap();
    let folder = library.watched_folders().add(&promos).unwrap();
    library.sync().run().unwrap();
    let promo = library
        .catalog()
        .track_id_for_home_id(&format!("folder:{folder}/promo.mp3"))
        .unwrap()
        .unwrap();
    let mut set = songs(&library, &["a", "c"]);
    set.insert(1, promo);
    let id = library
        .waiting_changes()
        .queue(&create("Set", set))
        .unwrap();

    let report = library.approve_changes().run(&[id]).unwrap();

    assert_eq!(members(&root, "Set"), ["a.mp3", "c.mp3"]);
    assert!(report.written[0].left_out[0].contains("promo"));
}

#[test]
fn a_change_stays_with_the_reason_while_the_home_cannot_be_written() {
    let (root, library) = library_at_home("busy");
    let id = library
        .waiting_changes()
        .queue(&create("Set", vec![]))
        .unwrap();
    let mut home = FaultyHome {
        readiness: WriteReadiness::Blocked("Close Rekordbox".into()),
        ..FaultyHome::holding(&root)
    };

    let report = library
        .approve_changes()
        .write_to(&mut home, &[id])
        .unwrap();

    assert!(report.written.is_empty());
    let waiting = library.waiting_changes().list().unwrap();
    assert_eq!(waiting[0].problem.as_deref(), Some("Close Rekordbox"));
    assert!(!waiting[0].partly_written);
}

#[test]
fn a_change_whose_playlist_is_gone_stays_and_the_others_are_written() {
    let (root, library) = library_at_home("gone");
    let waiting = library.waiting_changes();
    let song = songs(&library, &["a"]);
    let gone = waiting.queue(&add_to("Friday", song.clone())).unwrap();
    let possible = waiting.queue(&create("Set", song)).unwrap();
    std::fs::remove_file(root.join("Playlists/Friday.m3u8")).unwrap();

    library.approve_changes().run(&[gone, possible]).unwrap();

    assert_eq!(members(&root, "Set"), ["a.mp3"]);
    let left = library.waiting_changes().list().unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].id, gone);
    assert_eq!(
        left[0].problem.as_deref(),
        Some("The playlist Friday is no longer in your music library")
    );
}

#[test]
fn a_change_that_fails_partway_stays_marked_as_partly_written() {
    let (root, library) = library_at_home("partway");
    let change = create("Set", songs(&library, &["a", "b", "c"]));
    let id = library.waiting_changes().queue(&change).unwrap();
    let mut home = FaultyHome {
        takes: 2,
        ..FaultyHome::holding(&root)
    };

    library
        .approve_changes()
        .write_to(&mut home, &[id])
        .unwrap();

    let waiting = library.waiting_changes().list().unwrap();
    assert!(waiting[0].partly_written);
    let problem = waiting[0].problem.as_deref().unwrap();
    assert!(problem.contains("2 of 3 songs"), "{problem}");
    assert!(problem.contains("the disk is full"), "{problem}");
}

#[test]
fn a_change_approved_with_no_home_chosen_stays() {
    let library = Library::in_memory().unwrap();
    let id = library
        .waiting_changes()
        .queue(&create("Set", vec![]))
        .unwrap();

    let report = library.approve_changes().run(&[id]).unwrap();

    assert_eq!(
        report.kept[0].problem.as_deref(),
        Some("Choose your music library first")
    );
}

// ── A teaching playlist whose tag already has songs ─────────────────────

#[test]
fn songs_a_tag_already_has_wait_to_be_added_to_its_playlist() {
    let (root, library) = library_at_home("teach");
    let tagged = songs(&library, &["b"]);
    library.catalog().seed(tagged[0], "STILL").unwrap();

    let outcome = library
        .mark_training_playlist()
        .run(
            &HomePlaylistId("Friday.m3u8".into()),
            Some("STILL"),
            Some(ExistingExamples::AddWhenApproved),
        )
        .unwrap();

    assert_eq!(
        outcome,
        MarkOutcome::Linked {
            label: "STILL".into()
        }
    );
    assert!(members(&root, "Friday").is_empty());
    let waiting: Vec<ChangeId> = library
        .waiting_changes()
        .list()
        .unwrap()
        .iter()
        .map(|change| change.id)
        .collect();
    library.approve_changes().run(&waiting).unwrap();
    assert_eq!(members(&root, "Friday"), ["b.mp3"]);
}

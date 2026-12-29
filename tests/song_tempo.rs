//! Measured tempos: which songs vote, and when the choice is made again.

use curria::Library;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::VERSION as EMBEDDING_VERSION;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::features::{self, AudioFeatures, TempoCandidate};
use curria::song_tempo::{Grade, MeasuredTempo};

const FEATURES: &str = include_str!("fixtures/tone.mp3.features.json");

/// A song at `path` with this file BPM, sounding like `sound`.
fn add_song(library: &Library, path: &str, file_bpm: Option<f64>, sound: [f32; 2]) -> TrackId {
    let track = library
        .catalog()
        .upsert_track(&TrackMetadata {
            path: path.to_string(),
            bpm: file_bpm,
            ..Default::default()
        })
        .unwrap();
    let mut embedding = vec![0.0; 512];
    embedding[..2].copy_from_slice(&sound);
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 0.0,
        embedding,
    };
    library
        .embeddings()
        .write(
            track,
            &TrackEmbedding::from_chunks(vec![chunk]),
            EMBEDDING_VERSION,
        )
        .unwrap();
    track
}

/// Analysis heard 168 and 84, few onsets per beat, on a steady beat.
fn analyze_as_168_or_84(library: &Library, track: TrackId) {
    let mut features: AudioFeatures = serde_json::from_str(FEATURES).unwrap();
    features.tempo_candidates = [168.0, 84.0]
        .map(|bpm| TempoCandidate {
            bpm,
            strength: 1.0,
            octave_of_primary: None,
        })
        .to_vec();
    features.beat_confidence = 0.5;
    features.onset_rate = 3.0;
    library
        .features()
        .upsert(track, &features, features::VERSION)
        .unwrap();
}

fn measured(library: &Library, track: TrackId) -> MeasuredTempo {
    library.tempos().all().unwrap()[&track]
}

#[test]
fn a_bpm_curria_wrote_never_votes() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    analyze_as_168_or_84(&library, song);
    let written = add_song(&library, "/music/written.m4a", Some(84.0), [1.0, 0.0]);
    library.tempos().record_written(written, 84.0).unwrap();

    library.measure_tempo().run().unwrap();

    // With no one to vote, the octave choice cannot be confirmed.
    assert_eq!(measured(&library, song).grade, Grade::Estimate);
}

#[test]
fn a_file_bpm_votes() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    analyze_as_168_or_84(&library, song);
    add_song(&library, "/music/tagged.mp3", Some(85.0), [1.0, 0.0]);

    library.measure_tempo().run().unwrap();

    assert_eq!(
        measured(&library, song),
        MeasuredTempo {
            bpm: Some(84.0),
            grade: Grade::Sure
        }
    );
}

#[test]
fn a_new_file_bpm_changes_its_neighbours_tempo_on_the_next_run() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    analyze_as_168_or_84(&library, song);
    add_song(&library, "/music/tagged.mp3", Some(85.0), [1.0, 0.0]);
    library.measure_tempo().run().unwrap();
    add_song(&library, "/music/fast.mp3", Some(170.0), [1.0, 0.01]);
    add_song(&library, "/music/faster.mp3", Some(172.0), [1.0, 0.02]);

    library.measure_tempo().run().unwrap();

    assert_eq!(measured(&library, song).grade, Grade::None);
}

#[test]
fn the_check_counts_songs_whose_sure_tempo_matches_their_file() {
    let library = Library::in_memory().unwrap();
    let right = add_song(&library, "/music/right.mp3", Some(84.0), [1.0, 0.0]);
    analyze_as_168_or_84(&library, right);
    add_song(&library, "/music/neighbour.mp3", Some(86.0), [1.0, 0.0]);

    let check = library.measure_tempo().run().unwrap();

    assert_eq!((check.songs, check.agreeing), (1, 1));
}

#[test]
fn a_tempo_the_user_set_votes_in_place_of_the_file_bpm() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    analyze_as_168_or_84(&library, song);
    let corrected = add_song(&library, "/music/corrected.mp3", Some(170.0), [1.0, 0.0]);
    library.choose_tempo().set(corrected, 85).unwrap();

    library.measure_tempo().run().unwrap();

    assert_eq!(
        measured(&library, song),
        MeasuredTempo {
            bpm: Some(84.0),
            grade: Grade::Sure
        }
    );
}

#[test]
fn a_tempo_the_user_set_votes_even_if_curria_wrote_the_songs_bpm() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    analyze_as_168_or_84(&library, song);
    let written = add_song(&library, "/music/written.m4a", Some(84.0), [1.0, 0.0]);
    library.tempos().record_written(written, 84.0).unwrap();
    library.choose_tempo().set(written, 84).unwrap();

    library.measure_tempo().run().unwrap();

    assert_eq!(measured(&library, song).grade, Grade::Sure);
}

#[test]
fn a_song_whose_tempo_the_user_set_is_left_out_of_the_check() {
    let library = Library::in_memory().unwrap();
    let corrected = add_song(&library, "/music/corrected.mp3", Some(84.0), [1.0, 0.0]);
    analyze_as_168_or_84(&library, corrected);
    add_song(&library, "/music/neighbour.mp3", Some(86.0), [1.0, 0.0]);
    library.choose_tempo().set(corrected, 84).unwrap();

    let check = library.measure_tempo().run().unwrap();

    assert_eq!(check.songs, 0);
}

mod choosing {
    use curria::Library;
    use curria::catalog::{TrackId, TrackMetadata};

    fn sync_song(library: &Library, home_id: &str, file_bpm: Option<f64>) -> TrackId {
        let metadata = TrackMetadata {
            path: format!("/music/{home_id}.m4a"),
            title: Some("Train".into()),
            artist: Some("Nico".into()),
            bpm: file_bpm,
            ..Default::default()
        };
        library.catalog().sync_track(home_id, &metadata).unwrap().id
    }

    fn shown_bpm(library: &Library, song: TrackId) -> Option<f64> {
        let shown = library.tempos().shown().unwrap();
        shown.get(&song).map(|tempo| tempo.bpm)
    }

    #[test]
    fn every_copy_of_the_song_gets_the_tempo() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", Some(140.0));
        let copy = sync_song(&library, "copy", None);

        library.choose_tempo().set(song, 70).unwrap();

        assert_eq!(shown_bpm(&library, song), Some(70.0));
        assert_eq!(shown_bpm(&library, copy), Some(70.0));
    }

    #[test]
    fn a_later_sync_with_another_file_bpm_leaves_the_tempo() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", Some(120.0));
        library.choose_tempo().set(song, 70).unwrap();

        sync_song(&library, "song", Some(140.0));

        assert_eq!(shown_bpm(&library, song), Some(70.0));
    }

    #[test]
    fn taking_it_back_shows_the_file_bpm_again_on_every_copy() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", Some(140.0));
        let copy = sync_song(&library, "copy", None);
        library.choose_tempo().set(song, 70).unwrap();

        library.choose_tempo().take_back(copy).unwrap();

        assert_eq!(shown_bpm(&library, song), Some(140.0));
        assert_eq!(shown_bpm(&library, copy), None);
    }

    #[test]
    fn a_number_outside_30_to_300_is_refused() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", Some(140.0));

        for bpm in [0, 29, 301] {
            let refused = library.choose_tempo().set(song, bpm).unwrap_err();
            assert_eq!(refused.to_string(), "A tempo is from 30 to 300 BPM");
        }
        assert_eq!(shown_bpm(&library, song), Some(140.0));
    }

    #[test]
    fn the_lowest_and_highest_tempos_are_taken() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", None);

        for bpm in [30, 300] {
            library.choose_tempo().set(song, bpm).unwrap();
            assert_eq!(shown_bpm(&library, song), Some(f64::from(bpm)));
        }
    }
}

mod writing {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use anyhow::{Result, bail};
    use curria::catalog::home::{HomeLibrary, HomeSnapshot, HomeTrack};
    use curria::catalog::{TrackId, TrackMetadata};
    use curria::song_tempo::{BpmOffer, Grade, MeasuredTempo, TEMPO_VERSION, TempoCheck};
    use curria::{HomeChange, HomeLocation, HomePlaylistId, HomeTrackId, Library, WriteReadiness};

    const PASSED: TempoCheck = TempoCheck {
        songs: 100,
        agreeing: 99,
        version: TEMPO_VERSION,
    };

    fn library_at_music() -> Library {
        let library = Library::in_memory().unwrap();
        let home = HomeLocation::AppleMusic {
            backup_dir: PathBuf::from("/tmp/unused"),
        };
        library.homes().set_home(&home).unwrap();
        library
    }

    fn music_song(library: &Library, home_id: &str, file_bpm: Option<f64>) -> TrackId {
        let meta = TrackMetadata {
            path: format!("/music/{home_id}.m4a"),
            title: Some(home_id.to_string()),
            bpm: file_bpm,
            ..Default::default()
        };
        library.catalog().sync_track(home_id, &meta).unwrap().id
    }

    fn measured_as(library: &Library, tempos: &[(TrackId, f64, Grade)]) {
        let tempos: Vec<_> = tempos
            .iter()
            .map(|&(song, bpm, grade)| {
                (
                    song,
                    MeasuredTempo {
                        bpm: Some(bpm),
                        grade,
                    },
                )
            })
            .collect();
        library
            .tempos()
            .replace_all(&tempos, TEMPO_VERSION)
            .unwrap();
    }

    fn waiting_bpms(library: &Library) -> Vec<(TrackId, u32)> {
        library
            .waiting_changes()
            .list()
            .unwrap()
            .into_iter()
            .filter_map(|waiting| match waiting.change {
                HomeChange::SetBpm { song, bpm, .. } => Some((song, bpm)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn only_sure_songs_with_no_bpm_are_queued() {
        let library = library_at_music();
        let sure = music_song(&library, "sure", None);
        let estimate = music_song(&library, "estimate", None);
        let tagged = music_song(&library, "tagged", Some(120.0));
        measured_as(
            &library,
            &[
                (sure, 84.2, Grade::Sure),
                (estimate, 76.0, Grade::Estimate),
                (tagged, 60.0, Grade::Sure),
            ],
        );
        library.tempos().save_check(PASSED).unwrap();

        library.queue_bpm_writes().run().unwrap();

        assert_eq!(waiting_bpms(&library), vec![(sure, 84)]);
    }

    #[test]
    fn a_song_missing_from_the_home_is_not_offered() {
        let library = library_at_music();
        let in_music = music_song(&library, "in-music", None);
        let missing = music_song(&library, "missing", None);
        library
            .catalog()
            .mark_absent_except(&[in_music].into())
            .unwrap();
        measured_as(
            &library,
            &[(in_music, 84.0, Grade::Sure), (missing, 90.0, Grade::Sure)],
        );
        library.tempos().save_check(PASSED).unwrap();

        library.queue_bpm_writes().run().unwrap();

        assert_eq!(waiting_bpms(&library), vec![(in_music, 84)]);
    }

    #[test]
    fn queuing_twice_does_not_queue_a_song_twice() {
        let library = library_at_music();
        let sure = music_song(&library, "sure", None);
        measured_as(&library, &[(sure, 84.0, Grade::Sure)]);
        library.tempos().save_check(PASSED).unwrap();
        library.queue_bpm_writes().run().unwrap();

        library.queue_bpm_writes().run().unwrap();

        assert_eq!(waiting_bpms(&library).len(), 1);
    }

    #[test]
    fn the_users_tempo_is_queued_before_a_sure_measured_one() {
        let library = library_at_music();
        let corrected = music_song(&library, "corrected", None);
        let unmeasured = music_song(&library, "unmeasured", None);
        let tagged = music_song(&library, "tagged", Some(120.0));
        measured_as(&library, &[(corrected, 142.0, Grade::Sure)]);
        library.tempos().save_check(PASSED).unwrap();
        library.choose_tempo().set(corrected, 71).unwrap();
        library.choose_tempo().set(unmeasured, 90).unwrap();
        library.choose_tempo().set(tagged, 60).unwrap();

        library.queue_bpm_writes().run().unwrap();

        assert_eq!(
            waiting_bpms(&library),
            vec![(corrected, 71), (unmeasured, 90)]
        );
    }

    #[test]
    fn setting_a_tempo_queues_nothing() {
        let library = library_at_music();
        let song = music_song(&library, "song", None);

        library.choose_tempo().set(song, 71).unwrap();

        assert_eq!(waiting_bpms(&library), vec![]);
    }

    #[test]
    fn a_waiting_bpm_takes_the_tempo_the_user_sets() {
        let library = library_at_music();
        let (train, _) = queue_84_for_train(&library);

        library.choose_tempo().set(train, 71).unwrap();

        assert_eq!(waiting_bpms(&library), vec![(train, 71)]);
    }

    #[test]
    fn a_waiting_bpm_goes_back_to_the_measured_one_when_the_tempo_is_taken_back() {
        let library = library_at_music();
        let (train, _) = queue_84_for_train(&library);
        measured_as(&library, &[(train, 84.0, Grade::Sure)]);
        library.tempos().save_check(PASSED).unwrap();
        library.choose_tempo().set(train, 71).unwrap();

        library.choose_tempo().take_back(train).unwrap();

        assert_eq!(waiting_bpms(&library), vec![(train, 84)]);
    }

    #[test]
    fn a_waiting_bpm_is_removed_when_taking_the_tempo_back_leaves_none() {
        let library = library_at_music();
        let (train, _) = queue_84_for_train(&library);
        library.choose_tempo().set(train, 71).unwrap();

        library.choose_tempo().take_back(train).unwrap();

        assert_eq!(waiting_bpms(&library), vec![]);
    }

    #[test]
    fn a_waiting_bpm_of_another_song_is_left_alone() {
        let library = library_at_music();
        let (train, _) = queue_84_for_train(&library);
        let other = music_song(&library, "other", None);

        library.choose_tempo().set(other, 71).unwrap();

        assert_eq!(waiting_bpms(&library), vec![(train, 84)]);
    }

    #[test]
    fn a_failed_check_offers_nothing() {
        let library = library_at_music();
        let failed = TempoCheck {
            songs: 100,
            agreeing: 90,
            version: TEMPO_VERSION,
        };
        library.tempos().save_check(failed).unwrap();

        assert_eq!(
            library.queue_bpm_writes().offer().unwrap(),
            BpmOffer::NotReliable
        );
    }

    #[test]
    fn a_home_that_cannot_take_bpms_offers_nothing() {
        let library = Library::in_memory().unwrap();
        let home = HomeLocation::Traktor {
            collection_nml: PathBuf::from("/tmp/collection.nml"),
            backup_dir: PathBuf::from("/tmp/unused"),
        };
        library.homes().set_home(&home).unwrap();
        library.tempos().save_check(PASSED).unwrap();

        assert_eq!(
            library.queue_bpm_writes().offer().unwrap(),
            BpmOffer::HomeCannot
        );
    }

    /// A home holding one track, `train`, with this BPM, that records BPM writes.
    struct OneSongHome {
        bpm: Option<f64>,
        written: RefCell<Vec<u32>>,
    }

    impl HomeLibrary for OneSongHome {
        fn read(&self) -> Result<HomeSnapshot> {
            let metadata = TrackMetadata {
                path: "/music/train.m4a".into(),
                bpm: self.bpm,
                ..Default::default()
            };
            Ok(HomeSnapshot {
                tracks: vec![HomeTrack {
                    id: HomeTrackId("train".into()),
                    metadata,
                }],
                playlists: vec![],
                skipped: vec![],
            })
        }
        fn write_readiness(&self) -> WriteReadiness {
            WriteReadiness::Ready
        }
        fn back_up(&self) -> Result<Option<PathBuf>> {
            Ok(None)
        }
        fn add_to_playlist(&mut self, _: &HomePlaylistId, _: &HomeTrackId) -> Result<()> {
            bail!("not used")
        }
        fn create_playlist(
            &mut self,
            _: Option<&HomePlaylistId>,
            _: &str,
        ) -> Result<HomePlaylistId> {
            bail!("not used")
        }
        fn create_folder(&mut self, _: Option<&HomePlaylistId>, _: &str) -> Result<HomePlaylistId> {
            bail!("not used")
        }
        fn set_bpm(&mut self, _: &HomeTrackId, bpm: u32) -> Result<()> {
            self.written.borrow_mut().push(bpm);
            Ok(())
        }
    }

    fn queue_84_for_train(library: &Library) -> (TrackId, curria::ChangeId) {
        let train = music_song(library, "train", None);
        let change = HomeChange::SetBpm {
            song: train,
            title: "train".into(),
            bpm: 84,
        };
        (train, library.waiting_changes().queue(&change).unwrap())
    }

    #[test]
    fn an_approved_bpm_is_written_and_remembered() {
        let library = library_at_music();
        let (train, change) = queue_84_for_train(&library);
        let mut home = OneSongHome {
            bpm: None,
            written: RefCell::new(vec![]),
        };

        library
            .approve_changes()
            .write_to(&mut home, &[change])
            .unwrap();

        assert_eq!(*home.written.borrow(), vec![84]);
        assert!(
            library
                .tempos()
                .voters()
                .unwrap()
                .iter()
                .all(|voter| voter.track_id != train)
        );
        let written: Option<f64> = library
            .db()
            .conn()
            .query_row(
                "SELECT bpm FROM written_bpms WHERE track_id = ?1",
                [train.0],
                |row| row.get(0),
            )
            .ok();
        assert_eq!(written, Some(84.0));
    }

    #[test]
    fn a_song_that_gained_a_bpm_is_left_alone_and_reported() {
        let library = library_at_music();
        let (_, change) = queue_84_for_train(&library);
        let mut home = OneSongHome {
            bpm: Some(85.0),
            written: RefCell::new(vec![]),
        };

        let report = library
            .approve_changes()
            .write_to(&mut home, &[change])
            .unwrap();

        assert!(home.written.borrow().is_empty());
        assert!(
            report.kept[0]
                .problem
                .as_deref()
                .unwrap()
                .contains("85 BPM")
        );
    }
}

//! Measured tempos: which songs vote, and when the choice is made again.

use curria::Library;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::VERSION as EMBEDDING_VERSION;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::features::intensity_repository::IntensityRepository;
use curria::features::{
    self, AudioFeatures, INTENSITY_PARTS, INTENSITY_VERSION, IntensityCurve, LevelIngredients,
    MeasuredIntensity, TempoCandidate,
};
use curria::song_tempo::{Grade, MeasuredTempo, WrittenBpm};

const FEATURES: &str = include_str!("fixtures/tone.mp3.features.json");

const SURE_84: WrittenBpm = WrittenBpm {
    bpm: 84.0,
    is_estimate: false,
};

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
        tagging: Vec::new(),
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

/// A five-minute song in which analysis heard these tempos, few onsets a beat.
fn heard(bpms: &[f32], beat_confidence: f32) -> AudioFeatures {
    let mut features: AudioFeatures = serde_json::from_str(FEATURES).unwrap();
    features.analyzed_secs = 300.0;
    features.tempo_candidates = bpms
        .iter()
        .map(|&bpm| TempoCandidate {
            bpm,
            strength: 1.0,
            octave_of_primary: None,
        })
        .collect();
    features.beat_confidence = beat_confidence;
    features.onset_rate = 3.0;
    features
}

fn analyze_as(library: &Library, track: TrackId, features: &AudioFeatures) {
    library
        .features()
        .upsert(track, features, features::VERSION)
        .unwrap();
}

/// Analysis heard 168 and 84, few onsets per beat, on a steady beat.
fn analyze_as_168_or_84(library: &Library, track: TrackId) {
    analyze_as(library, track, &heard(&[168.0, 84.0], 0.5));
}

/// The calmest intensity there is.
fn measure_as_calm(library: &Library, track: TrackId) {
    let nothing_happens = LevelIngredients {
        percussive: 0.0,
        onsets: 0.0,
        crest_factor: 30.0,
    };
    let measured = MeasuredIntensity::new(
        IntensityCurve::new([10.0; INTENSITY_PARTS]),
        nothing_happens,
    );
    IntensityRepository::new(library.db().conn())
        .write(track, &measured, INTENSITY_VERSION)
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
    library.tempos().record_written(written, SURE_84).unwrap();

    library.measure_tempo().run().unwrap();

    // With no one to vote, the octave choice cannot be confirmed.
    assert_eq!(measured(&library, song).grade, Grade::Estimate);
}

#[test]
fn a_bpm_changed_in_the_home_since_curria_wrote_it_votes() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    analyze_as_168_or_84(&library, song);
    let changed = add_song(&library, "/music/changed.m4a", Some(86.0), [1.0, 0.0]);
    library.tempos().record_written(changed, SURE_84).unwrap();

    library.measure_tempo().run().unwrap();

    assert_eq!(measured(&library, song).grade, Grade::Sure);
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

    // Outvoted, the song's own choice is no longer sure.
    assert_eq!(measured(&library, song).grade, Grade::Estimate);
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
    library.tempos().record_written(written, SURE_84).unwrap();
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

#[test]
fn measuring_again_gives_a_calm_song_the_same_tempo() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    analyze_as(&library, song, &heard(&[126.0], 0.2));
    measure_as_calm(&library, song);
    library.measure_tempo().run().unwrap();
    let first = measured(&library, song);

    library.measure_tempo().run().unwrap();

    assert_eq!(
        first,
        MeasuredTempo {
            bpm: Some(63.0),
            grade: Grade::Estimate
        }
    );
    assert_eq!(measured(&library, song), first);
}

#[test]
fn a_song_too_short_to_look_for_a_beat_is_not_measured() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/jingle.m4a", None, [1.0, 0.0]);
    let mut jingle = heard(&[], 0.0);
    jingle.analyzed_secs = 11.0;
    analyze_as(&library, song, &jingle);

    library.measure_tempo().run().unwrap();

    assert!(!library.tempos().all().unwrap().contains_key(&song));
}

#[test]
fn a_weak_beat_an_older_analysis_dropped_is_not_taken_for_none() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "/music/song.m4a", None, [1.0, 0.0]);
    library
        .features()
        .upsert(song, &heard(&[], 0.2), features::VERSION - 1)
        .unwrap();

    library.measure_tempo().run().unwrap();

    assert!(!library.tempos().all().unwrap().contains_key(&song));
}

mod choosing {
    use curria::Library;
    use curria::catalog::{TrackId, TrackMetadata};
    use curria::song_tempo::{Grade, MeasuredTempo, ShownBpm, TEMPO_VERSION, WrittenBpm};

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
        library.tempos().shown().unwrap()[&song].bpm()
    }

    fn shown_words(library: &Library, song: TrackId) -> String {
        library.tempos().shown().unwrap()[&song].in_full()
    }

    fn measure_as(library: &Library, song: TrackId, tempo: MeasuredTempo, version: i64) {
        library
            .tempos()
            .replace_all(&[(song, tempo)], version)
            .unwrap();
    }

    const NO_BEAT: MeasuredTempo = MeasuredTempo {
        bpm: None,
        grade: Grade::None,
    };

    #[test]
    fn use_original_brings_an_estimate_back() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", None);
        let estimate = MeasuredTempo {
            bpm: Some(66.25),
            grade: Grade::Estimate,
        };
        measure_as(&library, song, estimate, TEMPO_VERSION);

        library.choose_tempo().set(song, 68).unwrap();
        assert_eq!(shown_words(&library, song), "68 BPM");

        library.choose_tempo().take_back(song).unwrap();
        assert_eq!(shown_words(&library, song), "~66 BPM");
    }

    #[test]
    fn use_original_brings_ambient_back() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", None);
        measure_as(&library, song, NO_BEAT, TEMPO_VERSION);

        library.choose_tempo().set(song, 43).unwrap();
        assert_eq!(shown_words(&library, song), "43 BPM");

        library.choose_tempo().take_back(song).unwrap();
        assert_eq!(shown_words(&library, song), "Ambient");
    }

    #[test]
    fn a_song_an_older_version_left_blank_is_not_called_ambient() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", None);

        measure_as(&library, song, NO_BEAT, TEMPO_VERSION - 1);

        assert_eq!(library.tempos().shown().unwrap()[&song], ShownBpm::Unknown);
    }

    #[test]
    fn an_estimate_curria_wrote_is_shown_as_one_until_it_changes_in_the_home() {
        let library = Library::in_memory().unwrap();
        let song = sync_song(&library, "song", None);
        let written = WrittenBpm {
            bpm: 66.0,
            is_estimate: true,
        };
        library.tempos().record_written(song, written).unwrap();

        sync_song(&library, "song", Some(66.0));
        assert_eq!(shown_words(&library, song), "~66 BPM");

        sync_song(&library, "song", Some(68.0));
        assert_eq!(shown_words(&library, song), "68 BPM");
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
    use curria::song_tempo::{
        BpmKind, BpmOffer, Grade, MeasuredTempo, TEMPO_VERSION, TempoCheck, WrittenBpm,
    };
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

    fn waiting_changes(library: &Library) -> Vec<HomeChange> {
        let waiting = library.waiting_changes().list().unwrap();
        waiting.into_iter().map(|waiting| waiting.change).collect()
    }

    fn waiting_bpms(library: &Library) -> Vec<(TrackId, u32)> {
        waiting_changes(library)
            .into_iter()
            .filter_map(|change| match change {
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

        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

        assert_eq!(waiting_bpms(&library), vec![(sure, 84)]);
    }

    #[test]
    fn estimates_are_offered_and_queued_apart_from_sure_ones() {
        let library = library_at_music();
        let sure = music_song(&library, "sure", None);
        let estimate = music_song(&library, "estimate", None);
        measured_as(
            &library,
            &[(sure, 84.2, Grade::Sure), (estimate, 76.0, Grade::Estimate)],
        );
        library.tempos().save_check(PASSED).unwrap();
        assert_eq!(
            library.queue_bpm_writes().offer().unwrap(),
            BpmOffer::Ready {
                sure: 1,
                estimated: 1
            }
        );

        library.queue_bpm_writes().run(BpmKind::Estimated).unwrap();

        let queued = HomeChange::SetBpm {
            song: estimate,
            title: "estimate".into(),
            bpm: 76,
            is_estimate: true,
            replaces: None,
        };
        assert_eq!(waiting_changes(&library), [queued]);
    }

    #[test]
    fn an_estimate_queued_twice_waits_once() {
        let library = library_at_music();
        let estimate = music_song(&library, "estimate", None);
        measured_as(&library, &[(estimate, 76.0, Grade::Estimate)]);
        library.tempos().save_check(PASSED).unwrap();
        let queue = library.queue_bpm_writes();
        queue.run(BpmKind::Estimated).unwrap();

        queue.run(BpmKind::Estimated).unwrap();

        assert_eq!(waiting_bpms(&library), vec![(estimate, 76)]);
    }

    /// A song Music gives 126 BPM, which curria wrote as an estimate.
    fn song_written_as_126(library: &Library) -> TrackId {
        let song = music_song(library, "train", Some(126.0));
        let written = WrittenBpm {
            bpm: 126.0,
            is_estimate: true,
        };
        library.tempos().record_written(song, written).unwrap();
        library.tempos().save_check(PASSED).unwrap();
        song
    }

    #[test]
    fn a_bpm_curria_wrote_is_queued_for_correction_once_the_user_sets_another() {
        let library = library_at_music();
        let song = song_written_as_126(&library);
        library.choose_tempo().set(song, 63).unwrap();

        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

        let correction = HomeChange::SetBpm {
            song,
            title: "train".into(),
            bpm: 63,
            is_estimate: false,
            replaces: Some(126),
        };
        assert_eq!(waiting_changes(&library), [correction]);
    }

    #[test]
    fn a_bpm_curria_wrote_that_the_user_agrees_with_needs_no_correction() {
        let library = library_at_music();
        let song = song_written_as_126(&library);
        library.choose_tempo().set(song, 126).unwrap();

        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

        assert_eq!(waiting_bpms(&library), vec![]);
    }

    #[test]
    fn a_bpm_that_came_with_the_song_is_never_replaced() {
        let library = library_at_music();
        let song = music_song(&library, "song", Some(140.0));
        library.tempos().save_check(PASSED).unwrap();
        library.choose_tempo().set(song, 70).unwrap();

        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

        assert_eq!(waiting_bpms(&library), vec![]);
    }

    #[test]
    fn a_change_queued_before_estimates_can_still_be_read() {
        let library = library_at_music();
        library
            .db()
            .conn()
            .execute(
                "INSERT INTO waiting_changes (change) VALUES
                 ('{\"kind\":\"set_bpm\",\"song\":1,\"title\":\"Train\",\"bpm\":84}')",
                [],
            )
            .unwrap();

        let queued = HomeChange::SetBpm {
            song: TrackId(1),
            title: "Train".into(),
            bpm: 84,
            is_estimate: false,
            replaces: None,
        };
        assert_eq!(waiting_changes(&library), [queued]);
    }

    #[test]
    fn a_sure_change_never_turns_into_an_estimate() {
        let library = library_at_music();
        let song = music_song(&library, "song", None);
        measured_as(&library, &[(song, 126.0, Grade::Estimate)]);
        library.tempos().save_check(PASSED).unwrap();
        library.choose_tempo().set(song, 63).unwrap();
        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

        library.choose_tempo().take_back(song).unwrap();

        assert_eq!(waiting_bpms(&library), vec![]);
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

        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

        assert_eq!(waiting_bpms(&library), vec![(in_music, 84)]);
    }

    #[test]
    fn queuing_twice_does_not_queue_a_song_twice() {
        let library = library_at_music();
        let sure = music_song(&library, "sure", None);
        measured_as(&library, &[(sure, 84.0, Grade::Sure)]);
        library.tempos().save_check(PASSED).unwrap();
        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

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

        library.queue_bpm_writes().run(BpmKind::Sure).unwrap();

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
        fn set_bpm(&mut self, _: &HomeTrackId, bpm: u32, _: Option<u32>) -> Result<()> {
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
            is_estimate: false,
            replaces: None,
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

    fn queue_for_train(
        library: &Library,
        bpm: u32,
        is_estimate: bool,
        replaces: Option<u32>,
    ) -> (TrackId, curria::ChangeId) {
        let train = music_song(library, "train", replaces.map(f64::from));
        let change = HomeChange::SetBpm {
            song: train,
            title: "train".into(),
            bpm,
            is_estimate,
            replaces,
        };
        (train, library.waiting_changes().queue(&change).unwrap())
    }

    #[test]
    fn an_approved_estimate_is_remembered_as_one() {
        let library = library_at_music();
        let (train, change) = queue_for_train(&library, 66, true, None);
        let mut home = OneSongHome {
            bpm: None,
            written: RefCell::new(vec![]),
        };

        library
            .approve_changes()
            .write_to(&mut home, &[change])
            .unwrap();

        let written = library.tempos().written().unwrap()[&train];
        assert_eq!(
            written,
            WrittenBpm {
                bpm: 66.0,
                is_estimate: true
            }
        );
    }

    #[test]
    fn a_correction_replaces_the_bpm_curria_wrote() {
        let library = library_at_music();
        let (train, change) = queue_for_train(&library, 63, false, Some(126));
        let mut home = OneSongHome {
            bpm: Some(126.0),
            written: RefCell::new(vec![]),
        };

        library
            .approve_changes()
            .write_to(&mut home, &[change])
            .unwrap();

        assert_eq!(*home.written.borrow(), vec![63]);
        assert_eq!(library.tempos().written().unwrap()[&train].bpm, 63.0);
    }

    #[test]
    fn a_correction_leaves_a_bpm_changed_in_the_home_and_reports_it() {
        for (now, reason) in [
            (Some(64.0), "It has 64 BPM"),
            (None, "It no longer has the BPM curria wrote"),
        ] {
            let library = library_at_music();
            let (_, change) = queue_for_train(&library, 63, false, Some(126));
            let mut home = OneSongHome {
                bpm: now,
                written: RefCell::new(vec![]),
            };

            let report = library
                .approve_changes()
                .write_to(&mut home, &[change])
                .unwrap();

            assert!(home.written.borrow().is_empty());
            let problem = report.kept[0].problem.as_deref().unwrap();
            assert!(problem.contains(reason), "{problem}");
        }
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

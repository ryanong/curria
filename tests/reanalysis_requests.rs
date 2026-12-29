//! Asking for every song to be analyzed, or listened to, again: the request,
//! and how the plans pick songs measured before it.

use curria::Library;
use curria::catalog::{TrackId, TrackMetadata};
use curria::embedding::muq::MUQ_EMBEDDING_DIM;
use curria::embedding::muq_repository::MuqEmbedding;
use curria::embedding::repository::{ChunkEmbedding, TrackEmbedding};
use curria::embedding::{MUQ_VERSION, VERSION};
use curria::features::{
    self, AudioFeatures, INTENSITY_PARTS, INTENSITY_VERSION, IntensityCurve, LevelIngredients,
    MeasuredIntensity,
};

const LONG_AGO: &str = "2000-01-01 00:00:00";
const RESULT_TABLES: [&str; 4] = [
    "audio_features",
    "intensity_curves",
    "track_embeddings",
    "muq_track_embeddings",
];

fn add_song(library: &Library, name: &str) -> TrackId {
    let metadata = TrackMetadata {
        path: format!("/music/{name}.mp3"),
        ..Default::default()
    };
    library.catalog().upsert_track(&metadata).unwrap()
}

fn plain_features() -> AudioFeatures {
    AudioFeatures {
        analyzed_secs: 300.0,
        tempo_candidates: Vec::new(),
        beat_confidence: 0.0,
        tempo_stability: None,
        onset_rate: 0.0,
        hpss_ratio: 0.5,
        attack_sharpness: 0.0,
        decay_time: None,
        lufs: -20.0,
        crest_factor: 10.0,
        dynamic_range: 5.0,
        key_sequence: Vec::new(),
        key_confidence: 0.0,
        mode: None,
        modulation_count: 0,
        spectral_centroid: 1000.0,
        spectral_rolloff: 3000.0,
        spectral_flatness: 0.1,
        spectral_bandwidth: 1500.0,
        stereo_width: 0.0,
        low_end_energy: 0.2,
        timbre_jitter: 0.05,
    }
}

fn analyze_by_hand(library: &Library, track: TrackId) {
    library
        .features()
        .upsert(track, &plain_features(), features::VERSION)
        .unwrap();
    let intensity = MeasuredIntensity::new(
        IntensityCurve::new([50.0; INTENSITY_PARTS]),
        LevelIngredients {
            percussive: 0.5,
            onsets: 0.5,
            crest_factor: 14.0,
        },
    );
    library
        .intensity()
        .write(track, &intensity, INTENSITY_VERSION)
        .unwrap();
}

fn listen_by_hand(library: &Library, track: TrackId) {
    let chunk = ChunkEmbedding {
        chunk_index: 0,
        offset_secs: 1.5,
        embedding: vec![0.1; 512],
    };
    library
        .embeddings()
        .write(track, &TrackEmbedding::from_chunks(vec![chunk]), VERSION)
        .unwrap();
    let muq = MuqEmbedding {
        vector: vec![0.03125; MUQ_EMBEDDING_DIM],
        window_count: 10,
    };
    library
        .muq_embeddings()
        .write(track, &muq, MUQ_VERSION)
        .unwrap();
}

/// Makes every stored result look as if it was written long ago, so a
/// request made now is newer without waiting a second.
fn age_results(library: &Library) {
    for table in RESULT_TABLES {
        library
            .db()
            .conn()
            .execute(&format!("UPDATE {table} SET created_at = ?1"), [LONG_AGO])
            .unwrap();
    }
}

fn created_at(library: &Library, table: &str) -> String {
    library
        .db()
        .conn()
        .query_row(&format!("SELECT created_at FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
}

fn planned_for_analysis(library: &Library) -> Vec<TrackId> {
    let plan = library.analyze().plan(false).unwrap();
    let mut ids: Vec<TrackId> = plan.tracks.iter().map(|t| t.source.id).collect();
    ids.sort();
    ids
}

fn planned_for_listening(library: &Library) -> Vec<TrackId> {
    let plan = library.ingest().plan(false).unwrap();
    let mut ids: Vec<TrackId> = plan.tracks.iter().map(|t| t.source.id).collect();
    ids.sort();
    ids
}

/// Four songs analyzed and listened to long ago.
fn measured_library() -> (Library, Vec<TrackId>) {
    let library = Library::in_memory().unwrap();
    let songs: Vec<TrackId> = (0..4)
        .map(|i| add_song(&library, &format!("song {i}")))
        .collect();
    for &song in &songs {
        analyze_by_hand(&library, song);
        listen_by_hand(&library, song);
    }
    age_results(&library);
    (library, songs)
}

#[test]
fn rewriting_a_result_moves_its_time_forward() {
    let library = Library::in_memory().unwrap();
    let song = add_song(&library, "song");
    analyze_by_hand(&library, song);
    listen_by_hand(&library, song);
    age_results(&library);

    analyze_by_hand(&library, song);
    listen_by_hand(&library, song);

    for table in RESULT_TABLES {
        assert!(
            created_at(&library, table).as_str() > LONG_AGO,
            "{table} kept its old time"
        );
    }
}

#[test]
fn requesting_twice_keeps_one_request_with_the_later_time() {
    let library = Library::in_memory().unwrap();
    library.request_analysis_again().unwrap();
    library
        .db()
        .conn()
        .execute(
            "UPDATE reanalysis_requests SET requested_at = ?1",
            [LONG_AGO],
        )
        .unwrap();

    library.request_analysis_again().unwrap();

    let requests: Vec<(String, String)> = library
        .db()
        .conn()
        .prepare("SELECT kind, requested_at FROM reanalysis_requests")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].0, "analysis");
    assert!(requests[0].1.as_str() > LONG_AGO);
}

#[test]
fn listening_requests_are_kept_apart_from_analysis_requests() {
    let library = Library::in_memory().unwrap();

    library.request_analysis_again().unwrap();
    library.request_listening_again().unwrap();

    let kinds: i64 = library
        .db()
        .conn()
        .query_row("SELECT count(*) FROM reanalysis_requests", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(kinds, 2);
}

#[test]
fn after_an_analysis_request_every_song_is_planned() {
    let (library, songs) = measured_library();

    library.request_analysis_again().unwrap();

    assert_eq!(planned_for_analysis(&library), songs);
}

#[test]
fn after_half_are_analyzed_again_only_the_rest_are_planned() {
    let (library, songs) = measured_library();
    library.request_analysis_again().unwrap();

    analyze_by_hand(&library, songs[0]);
    analyze_by_hand(&library, songs[1]);

    assert_eq!(planned_for_analysis(&library), songs[2..].to_vec());
}

#[test]
fn without_an_analysis_request_measured_songs_are_not_planned() {
    let (library, _) = measured_library();

    library.request_listening_again().unwrap();

    assert!(planned_for_analysis(&library).is_empty());
}

#[test]
fn after_a_listening_request_every_song_is_planned() {
    let (library, songs) = measured_library();

    library.request_listening_again().unwrap();

    assert_eq!(planned_for_listening(&library), songs);
}

#[test]
fn after_half_are_listened_to_again_only_the_rest_are_planned() {
    let (library, songs) = measured_library();
    library.request_listening_again().unwrap();

    listen_by_hand(&library, songs[0]);
    listen_by_hand(&library, songs[1]);

    assert_eq!(planned_for_listening(&library), songs[2..].to_vec());
}

#[test]
fn without_a_listening_request_heard_songs_are_not_planned() {
    let (library, _) = measured_library();

    library.request_analysis_again().unwrap();

    assert!(planned_for_listening(&library).is_empty());
}

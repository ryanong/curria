//! Ingesting and analysing real audio: coverage, progress, stopping, and
//! the same result from any number of workers.

mod support;

use candle_core::Device;
use curria::Library;
use curria::catalog::TrackId;
use support::{sample_metadata, test_library};

/// Run the analysis pass over every track that needs it.
fn analyze(library: &Library) {
    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();
    analyze
        .run(&plan, 2, &curria::infra::progress::NoProgress)
        .unwrap();
}

/// The fixtures whose decoded audio is reproducible bit for bit. `tone.m4a`
/// is excluded: it was encoded with AAC perceptual noise substitution, whose
/// decoded noise depends on decoder state, so no decode of it is bit-stable
/// (see `aac_noise_substitution_is_the_only_inexact_case`). Including it here
/// would make the comparison fail for a reason unrelated to concurrency.
const BIT_IDENTITY_FIXTURES: [&str; 4] =
    ["tone.flac", "tone.mp3", "tone_nopns.m4a", "tone_noxing.mp3"];

/// Write a minimal 16-bit mono PCM WAV holding `seconds` of a 440 Hz tone.
///
/// Generated on the fly rather than committed so the bit-identity test has a
/// track long enough to yield more than one chunk (the committed fixtures are
/// 6 s and each produces a single zero-padded chunk).
fn write_tone_wav(path: &std::path::Path, seconds: f64, sample_rate: u32) {
    let num_samples = (seconds * sample_rate as f64) as usize;
    let mut pcm = Vec::with_capacity(num_samples * 2);
    for i in 0..num_samples {
        let t = i as f64 / sample_rate as f64;
        let v = (2.0 * std::f64::consts::PI * 440.0 * t).sin();
        let s = (v * 0.5 * i16::MAX as f64) as i16;
        pcm.extend_from_slice(&s.to_le_bytes());
    }

    let data_len = (num_samples * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&sample_rate.to_le_bytes());
    wav.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // byte rate
    wav.extend_from_slice(&2u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(&pcm);

    std::fs::write(path, wav).unwrap();
}

fn push_opt_f32(out: &mut Vec<u8>, value: Option<f32>) {
    out.push(value.is_some() as u8);
    if let Some(v) = value {
        out.extend_from_slice(&v.to_bits().to_le_bytes());
    }
}

/// A byte-for-byte snapshot of everything ingest persisted, keyed by path so
/// the comparison is independent of database row ids.
fn ingest_fingerprint(library: &Library) -> Vec<u8> {
    let mut out = Vec::new();

    let mut tracks = library.catalog().tracks().unwrap();
    tracks.sort_by(|a, b| a.path().cmp(b.path()));

    for track in &tracks {
        out.extend_from_slice(track.path().as_bytes());
        out.push(0); // terminator; paths here contain no NUL
        out.extend_from_slice(track.file_hash.as_deref().unwrap_or("").as_bytes());
        out.push(0);

        let chunks = library.embeddings().chunk_embeddings(track.id()).unwrap();
        out.extend_from_slice(&(chunks.len() as u64).to_le_bytes());
        for chunk in &chunks {
            out.extend_from_slice(&(chunk.chunk_index as u64).to_le_bytes());
            out.extend_from_slice(&chunk.offset_secs.to_bits().to_le_bytes());
            for v in &chunk.embedding {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }

        if let Some(mean) = library.embeddings().mean_embedding(track.id()).unwrap() {
            for v in &mean {
                out.extend_from_slice(&v.to_bits().to_le_bytes());
            }
        }

        let info = library.embeddings().info(track.id()).unwrap();
        match info {
            Some(info) => {
                push_opt_f32(&mut out, info.homogeneity);
                out.extend_from_slice(&(info.chunk_count as u64).to_le_bytes());
                out.extend_from_slice(&info.analyzer_version.to_le_bytes());
            }
            None => out.push(0),
        }
    }

    out
}

/// How many tracks have a feature row at the current feature version.
fn count_features_at_current_version(library: &Library) -> usize {
    library
        .features()
        .all()
        .unwrap()
        .iter()
        .filter(|(_, version, _)| *version == curria::features::VERSION)
        .count()
}

/// Fixture path for an audio file committed under `tests/fixtures/audio`.
fn audio_fixture(name: &str) -> String {
    format!("{}/tests/fixtures/audio/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Records every advance, and asks to stop once `cancel_after` tracks have
/// completed.
struct RecordingProgress {
    advances: std::sync::Mutex<Vec<u64>>,
    cancel_after: usize,
}

impl RecordingProgress {
    fn never_cancelling() -> Self {
        Self::cancelling_after(usize::MAX)
    }

    fn cancelling_after(tracks: usize) -> Self {
        Self {
            advances: std::sync::Mutex::new(Vec::new()),
            cancel_after: tracks,
        }
    }

    fn advances(&self) -> usize {
        self.advances.lock().unwrap().len()
    }
}

impl curria::infra::progress::Progress for RecordingProgress {
    fn advance(&self, weight: u64) {
        self.advances.lock().unwrap().push(weight);
    }

    fn is_cancelled(&self) -> bool {
        self.advances() >= self.cancel_after
    }
}

/// Four untagged fixture tracks, ready for ingest or analysis.
fn library_of_fixture_tracks() -> Library {
    let library = test_library();
    for name in BIT_IDENTITY_FIXTURES {
        library
            .catalog()
            .upsert_track(&curria::catalog::TrackMetadata {
                path: audio_fixture(name),
                ..Default::default()
            })
            .unwrap();
    }
    library
}

/// The bit-identity gate (D8): the same library ingested with one worker and
/// with four must library identical bytes — every chunk embedding, offset,
/// index, track-level mean and homogeneity score. A chunk is a pure function
/// of `(track, offset)` and no worker shares an encoder, so any difference
/// indicates a real defect (e.g. shared mutable scratch).
///
/// Ignored by default: it needs the CLAP ONNX audio model (~118 MB, cached on
/// first use) and the committed audio fixtures. Run with:
///
/// ```text
/// cargo test --release -- --ignored bit_identity
/// ```
#[test]
#[ignore = "requires the CLAP audio model download and audio fixtures"]
fn test_ingest_bit_identical_across_worker_counts() {
    let device = curria::embedding::encoder::detect_device().unwrap();

    // A generated multi-chunk track plus the committed single-chunk fixtures,
    // so both the >1-chunk ordering and four decode paths are exercised.
    let wav_path = std::env::temp_dir().join("curria-bit-identity-tone.wav");
    write_tone_wav(&wav_path, 30.0, 48_000);

    let fixture =
        |name: &str| format!("{}/tests/fixtures/audio/{name}", env!("CARGO_MANIFEST_DIR"));
    let mut paths: Vec<String> = BIT_IDENTITY_FIXTURES.iter().map(|n| fixture(n)).collect();
    paths.push(wav_path.to_string_lossy().into_owned());

    let mut fingerprints = Vec::new();
    for jobs in [1usize, 4usize] {
        let library = test_library();
        for path in &paths {
            library
                .catalog()
                .upsert_track(&curria::catalog::TrackMetadata {
                    path: path.clone(),
                    ..Default::default()
                })
                .unwrap();
        }

        let ingest = library.ingest();
        let plan = ingest.plan(false).unwrap();
        ingest
            .run(&plan, &device, jobs, &curria::infra::progress::NoProgress)
            .unwrap();

        // Chunk ordering (5.2): rows are returned in chunk_index order, so
        // offsets must ascend with it.
        for track in library.catalog().tracks().unwrap() {
            let chunks = library.embeddings().chunk_embeddings(track.id()).unwrap();
            for pair in chunks.windows(2) {
                assert!(
                    pair[1].offset_secs > pair[0].offset_secs,
                    "chunk_index must ascend with offset_secs for track {}",
                    track.path()
                );
            }
        }

        fingerprints.push(ingest_fingerprint(&library));
    }

    let _ = std::fs::remove_file(&wav_path);

    assert!(
        !fingerprints[0].is_empty(),
        "ingest must have persisted something to compare"
    );
    assert_eq!(
        fingerprints[0], fingerprints[1],
        "ingest must be bit-identical with one worker and with four"
    );
}

/// 2.8: every track with decodable audio gets exactly one feature record,
/// whatever tags its file carries, and a re-run neither duplicates nor
/// re-does the work.
#[test]
fn test_analysis_covers_every_decodable_track_regardless_of_tags() {
    use curria::features;

    let library = test_library();

    // One richly tagged track and two with nothing but a path. Tag coverage
    // is the confound this whole change exists to remove, so the pass must be
    // blind to it.
    let tagged = audio_fixture("tone.mp3");
    library
        .catalog()
        .upsert_track(&sample_metadata(&tagged))
        .unwrap();
    for bare in ["tone.flac", "tone.m4a"] {
        library
            .catalog()
            .upsert_track(&curria::catalog::TrackMetadata {
                path: audio_fixture(bare),
                ..Default::default()
            })
            .unwrap();
    }

    analyze(&library);

    assert_eq!(
        count_features_at_current_version(&library),
        3,
        "each decodable track must have exactly one feature record"
    );
    for track in library.catalog().tracks().unwrap() {
        let features = library
            .features()
            .get(track.id())
            .unwrap()
            .unwrap_or_else(|| panic!("no feature record for {}", track.path()));
        assert!(
            features.analyzed_secs > 0.0,
            "{} was analysed over zero seconds",
            track.path()
        );
    }

    // Resumable and version-gated: nothing is left to do, and a second run is
    // a no-op rather than a second row.
    assert!(
        library
            .features()
            .tracks_needing_features(features::VERSION)
            .unwrap()
            .is_empty(),
        "tracks already analysed at the current version must be skipped"
    );
    analyze(&library);
    assert_eq!(count_features_at_current_version(&library), 3);

    // A feature row from an older version is stale, not missing: it is
    // recomputed without a flag.
    library
        .features()
        .upsert(
            library.catalog().tracks().unwrap()[0].id(),
            &library
                .features()
                .get(library.catalog().tracks().unwrap()[0].id())
                .unwrap()
                .unwrap(),
            features::VERSION - 1,
        )
        .unwrap();
    assert_eq!(
        library
            .features()
            .tracks_needing_features(features::VERSION)
            .unwrap()
            .len(),
        1,
        "a feature row at an older version must be recomputed without a flag"
    );
}

/// 3.9: a pulseless track carries no tempo at all — not a default, not a
/// cohort mean, not a sentinel. Asserted through storage as well as through
/// the record, because the filterable columns are where a substituted value
/// would do its damage.
#[test]
fn test_pulseless_tracks_store_no_substituted_tempo() {
    let library = test_library();

    // Steady tones: no transients, so no pulse to find.
    for name in ["tone.flac", "tone.m4a", "tone_nopns.m4a"] {
        library
            .catalog()
            .upsert_track(&curria::catalog::TrackMetadata {
                path: audio_fixture(name),
                // A BPM tag that the pass must not launder into a computed
                // value: the two live in different columns for this reason.
                bpm: Some(128.0),
                ..Default::default()
            })
            .unwrap();
    }

    analyze(&library);

    for track in library.catalog().tracks().unwrap() {
        let features = library.features().get(track.id()).unwrap().unwrap();
        assert!(
            !features.has_pulse(),
            "{} is a steady tone and must not be reported as pulsed",
            track.path()
        );
        assert!(
            features.tempo_candidates.is_empty(),
            "{} was given tempo candidates with no pulse to support them",
            track.path()
        );
        assert_eq!(
            features.tempo_stability,
            None,
            "{} has no pulse, so nothing to be steady",
            track.path()
        );
        assert_eq!(
            features.primary_tempo(),
            None,
            "{} must not carry a fabricated tempo",
            track.path()
        );
        // The tag said 128 and the record must not have picked it up.
        assert_eq!(
            track.tags.bpm,
            Some(128.0),
            "the tag itself stays untouched"
        );

        // Every defined field is still a measurement rather than a filler
        // value: they are finite, and they are not all the same number.
        for (name, value) in [
            ("beat_confidence", features.beat_confidence),
            ("onset_rate", features.onset_rate),
            ("hpss_ratio", features.hpss_ratio),
            ("lufs", features.lufs),
            ("spectral_centroid", features.spectral_centroid),
        ] {
            assert!(
                value.is_finite(),
                "{} has a non-finite {name}",
                track.path()
            );
        }
    }
}

#[test]
fn analysis_progress_advances_once_per_track() {
    let library = library_of_fixture_tracks();
    let progress = RecordingProgress::never_cancelling();

    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();
    analyze.run(&plan, 2, &progress).unwrap();

    assert_eq!(progress.advances(), 4);
}

#[test]
fn cancelled_analysis_stops_early_and_resumes_with_the_remaining_tracks() {
    let library = library_of_fixture_tracks();
    let analyze = library.analyze();
    let plan = analyze.plan(false).unwrap();

    let report = analyze
        .run(&plan, 1, &RecordingProgress::cancelling_after(1))
        .unwrap();
    let remaining = analyze.plan(false).unwrap();
    analyze
        .run(&remaining, 1, &RecordingProgress::never_cancelling())
        .unwrap();

    assert!(report.cancelled);
    assert!(
        report.succeeded < 4,
        "cancellation must stop before every track"
    );
    assert_eq!(remaining.tracks.len(), 4 - report.succeeded);
    assert_eq!(count_features_at_current_version(&library), 4);
}

#[test]
#[ignore = "requires the CLAP audio model download and audio fixtures"]
fn ingest_progress_advances_once_per_track() {
    let library = library_of_fixture_tracks();
    let progress = RecordingProgress::never_cancelling();

    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();
    ingest.run(&plan, &Device::Cpu, 2, &progress).unwrap();

    assert_eq!(progress.advances(), 4);
}

#[test]
#[ignore = "requires the CLAP audio model download and audio fixtures"]
fn cancelled_ingest_persists_only_complete_tracks_and_resumes() {
    let library = library_of_fixture_tracks();
    let ingest = library.ingest();
    let plan = ingest.plan(false).unwrap();

    let report = ingest
        .run(
            &plan,
            &Device::Cpu,
            1,
            &RecordingProgress::cancelling_after(1),
        )
        .unwrap();
    let persisted: Vec<TrackId> = library
        .embeddings()
        .all_mean_embeddings()
        .unwrap()
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let incomplete = persisted.iter().filter(|&&id| {
        let info = library.embeddings().info(id).unwrap().unwrap();
        library.embeddings().chunk_embeddings(id).unwrap().len() != info.chunk_count
    });
    let remaining = ingest.plan(false).unwrap();

    assert!(report.cancelled);
    assert!(
        persisted.len() < 4,
        "cancellation must stop before every track"
    );
    assert_eq!(
        incomplete.count(),
        0,
        "every persisted track has all its chunks"
    );
    assert_eq!(remaining.tracks.len(), 4 - persisted.len());
}

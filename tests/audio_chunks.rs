//! Resampling audio, and placing and extracting chunks.

#[test]
fn test_audio_resample_identity() {
    let samples = vec![1.0f32, 0.5, -0.5, -1.0, 0.0];
    let result = curria::signal::resample(&samples, 44100, 44100).unwrap();
    assert_eq!(
        result, samples,
        "Identity resample should return same samples"
    );
}

#[test]
fn test_audio_resample_upsample() {
    // A 1 kHz tone doubled in rate: the band-limited resampler returns the
    // expected frame count and passes the tone through untouched, since
    // 1 kHz is far below either Nyquist limit.
    let src_rate = 22_050u32;
    let samples: Vec<f32> = (0..src_rate as usize)
        .map(|i| (2.0 * std::f64::consts::PI * 1_000.0 * i as f64 / src_rate as f64).sin() as f32)
        .collect();

    let result = curria::signal::resample(&samples, src_rate, 44_100).unwrap();

    // Doubling the rate doubles the frame count, less the filter delay the
    // resampler drops from the head to keep output frame `n` aligned with the
    // input instant it came from. That alignment is what feature timestamps
    // are read off, so it is worth the handful of frames.
    let expected = samples.len() * 2;
    let delay = expected - result.len();
    assert!(
        delay < 1_000,
        "expected about {expected} frames, got {} ({delay} short)",
        result.len()
    );

    // Skip the filter's start-up transient before checking the amplitude.
    let peak = result[2_000..result.len() - 2_000]
        .iter()
        .fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(
        (peak - 1.0).abs() < 0.01,
        "tone amplitude drifted to {peak}"
    );
}

#[test]
fn test_audio_chunk_count_is_adaptive() {
    use curria::signal::{MAX_CHUNKS, MIN_CHUNKS, chunk_count_for_duration};

    // clamp(floor(duration / 45), 4, 16): short tracks keep the old floor of
    // 4, long tracks get proportionally more coverage.
    assert_eq!(chunk_count_for_duration(60.0), MIN_CHUNKS);
    assert_eq!(chunk_count_for_duration(180.0), MIN_CHUNKS);
    assert_eq!(chunk_count_for_duration(360.0), 8);
    assert_eq!(chunk_count_for_duration(450.0), 10);
    assert_eq!(chunk_count_for_duration(4294.0), MAX_CHUNKS);
    assert_eq!(chunk_count_for_duration(0.0), MIN_CHUNKS);
}

#[test]
fn test_audio_chunk_offsets_stay_inside_the_sampling_span() {
    use curria::signal::{SPAN_END, SPAN_START, chunk_offsets};

    let duration = 600.0;
    let offsets = chunk_offsets(duration);

    assert!(!offsets.is_empty());
    // Intro and outro are excluded so that silence and applause do not
    // dominate the embedding.
    assert!(offsets[0] >= duration * SPAN_START - 1e-6);
    let last_end = offsets[offsets.len() - 1] + curria::signal::CHUNK_DURATION_SECS;
    assert!(last_end <= duration * SPAN_END + 1e-6);

    // Offsets are strictly increasing, so no chunk is sampled twice.
    for pair in offsets.windows(2) {
        assert!(pair[1] > pair[0]);
    }
}

#[test]
fn test_audio_extract_chunks() {
    // 60 seconds of audio at 48kHz
    let sample_rate = 48000u32;
    let duration_secs = 60.0;
    let total_samples = (duration_secs * sample_rate as f64) as usize;
    let samples: Vec<f32> = (0..total_samples).map(|i| (i as f32).sin()).collect();

    let chunks = curria::signal::extract_chunks(&samples, sample_rate);

    assert_eq!(chunks.len(), 4, "Should extract 4 chunks from 60s track");
    for chunk in &chunks {
        assert_eq!(
            chunk.samples.len(),
            (10.0 * sample_rate as f64) as usize,
            "Each chunk should be 10 seconds long"
        );
    }

    // Offsets are recorded so section search can report where a match is.
    for pair in chunks.windows(2) {
        assert!(pair[1].offset_secs > pair[0].offset_secs);
    }
}

#[test]
fn test_audio_extract_chunks_long_track_gets_more_coverage() {
    // 20 minutes at 48kHz: long enough to hit the adaptive upper range.
    let sample_rate = 48000u32;
    let total_samples = (1200.0 * sample_rate as f64) as usize;
    let samples: Vec<f32> = vec![0.25; total_samples];

    let chunks = curria::signal::extract_chunks(&samples, sample_rate);

    assert_eq!(
        chunks.len(),
        curria::signal::chunk_count_for_duration(1200.0),
        "long tracks must be sampled more densely than the old fixed 4 chunks"
    );
    assert!(chunks.len() > 4);
}

#[test]
fn test_audio_extract_chunks_short_track() {
    // 5 seconds of audio - too short for standard chunks
    let sample_rate = 48000u32;
    let total_samples = 5 * sample_rate as usize;
    let samples: Vec<f32> = vec![0.5; total_samples];

    let chunks = curria::signal::extract_chunks(&samples, sample_rate);

    // Should still get at least one chunk (padded)
    assert!(
        !chunks.is_empty(),
        "Should extract at least one chunk from short track"
    );
    assert_eq!(
        chunks[0].samples.len(),
        (10.0 * sample_rate as f64) as usize,
        "Short chunk should be zero-padded to 10 seconds"
    );
}

/// Chunk placement must be reproducible: identical durations yield identical
/// offsets, so re-ingesting the same file cannot silently shift the audio a
/// stored embedding was derived from.
#[test]
fn test_chunk_placement_is_deterministic() {
    for duration in [150.0, 369.0, 720.0, 4294.0] {
        let first = curria::signal::chunk_offsets(duration);
        for _ in 0..5 {
            assert_eq!(
                first,
                curria::signal::chunk_offsets(duration),
                "offsets for a {duration}s track must be stable across calls"
            );
        }
    }
}

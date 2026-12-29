//! The analysis pass: one streamed decode per track, one feature record and
//! one intensity curve out.
//!
//! This is the module that turns a file on disk into an [`Analysis`]. It
//! owns the ordering the estimators depend on — the onsets the tempo stage
//! picks are handed to the articulation and intensity stages, not re-derived — and
//! nothing else in the tree knows about files.
//!
//! # Whole-track, streamed
//!
//! The pass covers the track end to end rather than an excerpt. A tempogram
//! over a 40-second sample of a ten-minute track is a poor estimate of its
//! tempo, and `modulation_count` is not defined at all without continuity, so
//! an excerpt would make two of the five feature groups weaker measurements of
//! something slightly different. The cost of that choice is bounded by the
//! stream: audio is converted and reduced a packet at a time, so peak memory
//! is set by the per-frame series (~81 floats per frame, 59 MB for the
//! library's longest track) rather than by the decoded audio, which is never
//! held whole.
//!
//! # Why the two collectors see different audio
//!
//! [`StereoCollector`] is fed the interleaved samples at the file's own rate,
//! because the channel difference it measures is destroyed by the downmix that
//! everything else reads. Every other estimator consumes the mono,
//! analysis-rate stream, so they all describe the same audio as each other.

use anyhow::{Context, Result, bail};
use std::path::Path;

use crate::features::dynamics::DynamicsCollector;
use crate::features::fingerprint::{Fingerprint, FingerprintCollector};
use crate::features::frames::{ANALYSIS_SAMPLE_RATE, FrameCollector, FrameSeries};
use crate::features::harmonic_percussive::HarmonicPercussive;
use crate::features::stereo::StereoCollector;
use crate::features::tempo::Tempo;
use crate::features::{
    AudioFeatures, MeasuredIntensity, articulation, intensity, key, spectral, tempo,
};
use crate::signal::{StreamResampler, WindowedDecoder};

/// Everything one pass over a file measures.
#[derive(Debug, Clone)]
pub struct Analysis {
    pub features: AudioFeatures,
    pub intensity: MeasuredIntensity,
    /// Identifies the recording, whatever file it is in.
    pub fingerprint: Fingerprint,
    /// Decode warnings raised along the way.
    pub warnings: Vec<String>,
}

/// Analyse one audio file, end to end.
///
/// Fails only when the file cannot be opened or holds no decodable audio.
/// Every track that does decode gets a record, which is what makes feature
/// coverage complete by construction rather than by luck of which tags a file
/// happens to carry.
pub fn analyze_file(path: &Path) -> Result<Analysis> {
    let (series, stereo, dynamics, fingerprint, warnings) = collect(path)?;
    if series.frames == 0 {
        bail!("{} decoded to less than one analysis frame", path.display());
    }
    let tempo = tempo::estimate(&series);
    let split = HarmonicPercussive::of(&series);
    Ok(Analysis {
        intensity: intensity::estimate(&series, &split, &tempo.onsets, dynamics.crest_factor),
        features: assemble(&series, &split, tempo, stereo.width(), dynamics),
        fingerprint,
        warnings,
    })
}

/// Stream the file through the three accumulators.
///
/// Split out from [`analyze_file`] so the decode-and-reduce half can be tested
/// and profiled without the estimators, and so the estimator half is a pure
/// function of the series.
fn collect(
    path: &Path,
) -> Result<(
    FrameSeries,
    StereoCollector,
    crate::features::dynamics::Dynamics,
    Fingerprint,
    Vec<String>,
)> {
    let mut decoder = WindowedDecoder::open(path)?;
    let info = decoder.info();
    let channels = info.channels.max(1);

    let mut resampler = StreamResampler::new(info.sample_rate, ANALYSIS_SAMPLE_RATE)
        .with_context(|| format!("Cannot analyse {}", path.display()))?;
    let mut frames = FrameCollector::new();
    let mut dynamics = DynamicsCollector::new(ANALYSIS_SAMPLE_RATE);
    let mut stereo = StereoCollector::new();
    let mut fingerprint = FingerprintCollector::new();

    // Reused across packets so a long track does not allocate per block.
    let mut mono: Vec<f32> = Vec::new();
    let mut converted: Vec<f32> = Vec::new();

    while let Some(block_frames) = decoder.next_block()? {
        let interleaved = &decoder.block()[..block_frames * channels];
        stereo.push(interleaved, channels);

        mono.clear();
        mono.extend(
            interleaved
                .chunks_exact(channels)
                .map(|frame| frame.iter().sum::<f32>() / channels as f32),
        );

        converted.clear();
        resampler.push(&mono, &mut converted)?;
        frames.push(&converted);
        dynamics.push(&converted);
        fingerprint.push(&converted);
    }

    converted.clear();
    resampler.finish(&mut converted)?;
    frames.push(&converted);
    dynamics.push(&converted);
    fingerprint.push(&converted);

    Ok((
        frames.finish(),
        stereo,
        dynamics.finish(),
        fingerprint.finish(),
        decoder.take_warnings(),
    ))
}

/// The frame series and crest factor, for exploring measures in tests.
#[cfg(test)]
pub(crate) fn collect_for_probe(path: &Path) -> Result<(FrameSeries, f32)> {
    let (series, _, dynamics, ..) = collect(path)?;
    Ok((series, dynamics.crest_factor))
}

/// Gather the feature record from one track's reduced series and its tempo.
fn assemble(
    series: &FrameSeries,
    split: &HarmonicPercussive,
    tempo: Tempo,
    stereo_width: f32,
    dynamics: crate::features::dynamics::Dynamics,
) -> AudioFeatures {
    // The articulation stage reads the tempo stage's onsets rather than
    // picking its own, so `onset_rate` and `attack_sharpness` cannot end up
    // describing different sets of events.
    let articulation = articulation::estimate(series, split, &tempo.onsets);
    let key = key::estimate(series);
    let spectral = spectral::estimate(series);

    AudioFeatures {
        analyzed_secs: series.duration_secs(),

        tempo_candidates: tempo.candidates,
        beat_confidence: tempo.beat_confidence,
        tempo_stability: tempo.stability,
        onset_rate: tempo.onset_rate,

        hpss_ratio: articulation.hpss_ratio,
        attack_sharpness: articulation.attack_sharpness,
        decay_time: articulation.decay_time,

        lufs: dynamics.lufs,
        crest_factor: dynamics.crest_factor,
        dynamic_range: dynamics.dynamic_range,

        key_sequence: key.sequence,
        key_confidence: key.confidence,
        mode: key.mode,
        modulation_count: key.modulation_count,

        spectral_centroid: spectral.centroid,
        spectral_rolloff: spectral.rolloff,
        spectral_flatness: spectral.flatness,
        spectral_bandwidth: spectral.bandwidth,
        stereo_width,
        low_end_energy: spectral.low_end_energy,
        timbre_jitter: spectral.timbre_jitter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/audio")
            .join(name)
    }

    #[test]
    fn every_decodable_fixture_yields_one_record() {
        // The fixtures differ in container and in which tags they carry; none
        // of that reaches the pass, which reads audio only.
        for name in ["tone.mp3", "tone.m4a", "tone.flac", "tone_noxing.mp3"] {
            let path = fixture(name);
            let features = analyze_file(&path)
                .unwrap_or_else(|e| panic!("{name}: {e:#}"))
                .features;
            assert!(features.analyzed_secs > 0.0, "{name} analysed zero seconds");
            assert!(features.beat_confidence.is_finite());
        }
    }

    #[test]
    fn a_pure_tone_is_reported_as_pulseless_with_no_tempo() {
        // The fixtures are steady tones: no transients, so nothing to lock a
        // pulse to, and the record must say so rather than guess a tempo.
        let features = analyze_file(&fixture("tone.flac")).unwrap().features;
        assert!(!features.has_pulse(), "a steady tone has no pulse");
        assert_eq!(features.primary_tempo(), None);
        assert_eq!(features.tempo_stability, None);
    }

    #[test]
    fn measuring_intensity_leaves_the_feature_record_unchanged() {
        // Recorded by the pass at analyzer version 3.
        let recorded: AudioFeatures =
            serde_json::from_str(include_str!("../../tests/fixtures/tone.mp3.features.json"))
                .unwrap();

        let analysis = analyze_file(&fixture("tone.mp3")).unwrap();

        assert_eq!(analysis.features, recorded);
        assert!(analysis.intensity.at_tempo(None).overall() > 0.0);
    }
}

//! Checks the intensity formula on real songs: prints each listed file's
//! overall intensity and curve as if it had no tempo, and how far the curve
//! moves at -12 dB.
//!
//! `PROBE=list.tsv cargo test --release --lib intensity_probe -- --ignored --nocapture`
//! where each line is `group<TAB>path`.

use std::path::Path;

use crate::features::frames::FrameSeries;
use crate::features::harmonic_percussive::HarmonicPercussive;
use crate::features::intensity::{IntensityCurve, estimate};
use crate::features::pass::collect_for_probe;
use crate::features::tempo;

fn curve_of(series: &FrameSeries, crest_factor: f32) -> IntensityCurve {
    estimate(
        series,
        &HarmonicPercussive::of(series),
        &tempo::estimate(series).onsets,
        crest_factor,
    )
    .at_tempo(None)
}

/// The same frames as if the track were played `gain` times as loud.
fn scaled(series: &FrameSeries, gain: f32) -> FrameSeries {
    let power = gain * gain;
    FrameSeries {
        frames: series.frames,
        energy: series.energy.iter().map(|e| e * power).collect(),
        onset: series.onset.iter().map(|o| o * gain).collect(),
        bands: series.bands.iter().map(|b| b * gain).collect(),
        chroma: series.chroma.clone(),
        centroid: series.centroid.clone(),
        rolloff: series.rolloff.clone(),
        flatness: series.flatness.clone(),
        bandwidth: series.bandwidth.clone(),
        low_ratio: series.low_ratio.clone(),
    }
}

/// The version 1 formula's overall score: half absolute loudness, half onset
/// rate, for comparing against the current one.
fn version_one_overall(series: &FrameSeries, onsets: &[usize]) -> f64 {
    use crate::features::frames::{ANALYSIS_N_FFT, FRAME_SECS};
    use crate::features::intensity::INTENSITY_PARTS;
    let frames = series.frames;
    let total: f64 = (0..INTENSITY_PARTS)
        .map(|part| {
            let start = part * frames / INTENSITY_PARTS;
            let end = ((part + 1) * frames / INTENSITY_PARTS).max(start + 1);
            let energy = &series.energy[start..end];
            let mean = energy.iter().map(|&e| e as f64).sum::<f64>() / energy.len() as f64;
            let n = ANALYSIS_N_FFT as f64;
            let db = 10.0 * (2.0 * mean / (n * n * 0.375)).log10();
            let loudness = ((db + 41.0) / 33.0).clamp(0.0, 1.0);
            let count = onsets.iter().filter(|&&o| o >= start && o < end).count();
            let busyness =
                (count as f64 / ((end - start) as f64 * FRAME_SECS) / 10.0).clamp(0.0, 1.0);
            100.0 * (0.5 * loudness + 0.5 * busyness)
        })
        .sum();
    total / INTENSITY_PARTS as f64
}

fn sparkline(curve: &IntensityCurve) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    curve
        .parts()
        .iter()
        .map(|&v| BARS[((v / 100.0).clamp(0.0, 0.999) * 8.0) as usize])
        .collect()
}

#[test]
#[ignore]
fn intensity_probe() {
    let list = std::env::var("PROBE").expect("PROBE=list.tsv");
    println!("group\toverall\tgain_change\tparts_at_100\ttitle\tcurve\tparts\tversion_one");
    for line in std::fs::read_to_string(list).unwrap().lines() {
        let (group, path) = line.split_once('\t').unwrap();
        let Ok((series, crest_factor)) = collect_for_probe(Path::new(path)) else {
            continue;
        };
        let curve = curve_of(&series, crest_factor);
        let before = version_one_overall(&series, &tempo::estimate(&series).onsets);
        let gain_change = curve
            .parts()
            .iter()
            .zip(curve_of(&scaled(&series, 0.25), crest_factor).parts())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        let at_top = curve.parts().iter().filter(|&&v| v >= 99.5).count();
        let title = Path::new(path).file_stem().unwrap().to_string_lossy();
        let parts: Vec<String> = curve.parts().iter().map(|v| format!("{v:.1}")).collect();
        println!(
            "{group}\t{:.1}\t{gain_change:.1}\t{at_top}\t{title}\t{}\t{}\t{before:.1}",
            curve.overall(),
            sparkline(&curve),
            parts.join(","),
        );
    }
}

/// Times the whole analysis of the first 100 listed files, and the intensity
/// step within it.
#[test]
#[ignore]
fn intensity_timing() {
    use std::time::{Duration, Instant};
    let list = std::env::var("PROBE").expect("PROBE=list.tsv");
    let (mut whole, mut intensity) = (Duration::ZERO, Duration::ZERO);
    let mut files = 0;
    for line in std::fs::read_to_string(list).unwrap().lines().take(100) {
        let path = Path::new(line.split_once('\t').unwrap().1);
        let started = Instant::now();
        if crate::features::pass::analyze_file(path).is_err() {
            continue;
        }
        whole += started.elapsed();
        let (series, crest_factor) = collect_for_probe(path).unwrap();
        let onsets = tempo::estimate(&series).onsets;
        let started = Instant::now();
        estimate(
            &series,
            &HarmonicPercussive::of(&series),
            &onsets,
            crest_factor,
        );
        intensity += started.elapsed();
        files += 1;
    }
    println!("TIMING files {files} whole {whole:?} intensity {intensity:?}");
}

/// Brings a library's intensity up to the current version:
/// `LIBRARY=copy.db cargo test --release --lib reanalyze_library -- --ignored`.
/// Run it on a copy; it writes to the library.
#[test]
#[ignore]
fn reanalyze_library() {
    use crate::features::analyze_tracks::{AnalyzeTracks, default_analyze_jobs};
    let path = std::env::var("LIBRARY").expect("LIBRARY=copy.db");
    let db = crate::infra::db::Db::open(Path::new(&path)).unwrap();
    let analyze = AnalyzeTracks::new(&db);
    let plan = analyze.plan(false).unwrap();
    println!("REANALYZE planned {}", plan.tracks.len());
    let report = analyze
        .run(
            &plan,
            default_analyze_jobs(),
            &crate::infra::progress::NoProgress,
        )
        .unwrap();
    println!(
        "REANALYZE done {} unreadable {}",
        report.total,
        report.unreadable.len()
    );
}

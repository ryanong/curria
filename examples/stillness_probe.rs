//! A probe for candidate "stillness" features, run before any of them is
//! allowed into the schema.
//!
//! The problem it exists to settle: 353 tracks in the library have no detectable
//! pulse, and their manual labels split almost evenly — 150 STILL against 143
//! FLOWING. So pulselessness identifies candidates for STILL and then says
//! nothing. The stored features separate the two only weakly, and there is a
//! structural reason for that: every stored feature is an energy-weighted mean
//! over the frame series, so all of a track's *movement* is computed during the
//! pass and then discarded at the last step.
//!
//! This measures fourteen candidates that keep the movement, scores each against
//! the STILL/FLOWING boundary, and prints them next to the features we already
//! store so a new one has to earn its place rather than merely correlate with
//! the label.
//!
//! ```text
//! cargo run --release --example stillness_probe -- <db>
//! ```
//!
//! Nothing here is written to the database. The winners get implemented
//! properly in `src/analysis/`; the losers get recorded as having been tried.
//!
//! # Two confounds this has to dodge
//!
//! **Missed beats.** Some pulseless FLOWING tracks are not still at all — they
//! have beats the estimator failed to find, and one is called
//! `05 Need It [grid not accurate].m4a`. Those are a detection bug, not a
//! feature gap, and scoring against them would credit a stillness feature for
//! fixing something else. The 21 pulseless FLOWING tracks carrying a
//! human-written tempo are therefore held out of the comparison and reported
//! separately, as a check that the winning features call them beat-like.
//!
//! **Loudness and silence.** Level is a mastering choice, so every amplitude
//! measure here is taken in dB relative to the track's own 95th percentile
//! rather than absolutely, and frames below [`SILENCE_FLOOR_DB`] are excluded so
//! that a long fade-in cannot masquerade as development.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use rayon::prelude::*;

use curria::Library;
use curria::catalog::{Track, TrackId};
use curria::features::frames::{
    ANALYSIS_SAMPLE_RATE, FRAME_RATE, FRAME_SECS, FrameCollector, FrameSeries,
};
use curria::features::tempo;
use curria::lab::repository::LabRepository;
use curria::signal::{StreamResampler, WindowedDecoder};

/// Frames quieter than this, relative to the track's 95th-percentile frame
/// energy, are treated as not sounding and excluded from every time-varying
/// measure. 60 dB down is inaudible against the rest of the track.
const SILENCE_FLOOR_DB: f64 = -60.0;

/// Long-timescale window, in seconds.
///
/// Three seconds is long compared to a beat or a syllable and short compared to
/// a section, so window-to-window change reports musical development rather
/// than either texture or arrangement.
const DRIFT_WINDOW_SECS: f64 = 3.0;

/// Slowest and fastest swell periods considered, in seconds.
///
/// The tempogram floor is 40 BPM — a 1.5-second period — so this range starts
/// just below it and runs out to the length of a long ambient breath. Nothing
/// in this band is reachable by the tempo stage.
const SWELL_MIN_SECS: f64 = 1.5;
const SWELL_MAX_SECS: f64 = 50.0;

/// Decimation applied to the energy envelope before the swell search.
///
/// The slowest thing being looked for has a 1.5-second period, so 4.3 samples
/// per second is ample and makes the autocorrelation over 50-second lags cheap.
const SWELL_DECIMATION: usize = 10;

/// Drop, in dB, that defines the decay time after an onset.
const DECAY_DROP_DB: f64 = 10.0;

/// Longest decay measured, in seconds. Beyond this the tail is either inaudible
/// or interrupted by the next event.
const DECAY_MAX_SECS: f64 = 6.0;

/// Fewest onsets a track needs before its inter-onset statistics mean anything.
const MIN_ONSETS_FOR_IOI: usize = 8;

/// Fewest usable onsets before a median decay time is reported.
const MIN_ONSETS_FOR_DECAY: usize = 5;

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let db = args
        .next()
        .map(PathBuf::from)
        .unwrap_or(curria::infra::paths::default_db_path()?);
    let library = Library::open_with(&db, Default::default())?;

    let tracks: HashMap<TrackId, Track> = library
        .catalog()
        .tracks()?
        .into_iter()
        .map(|t| (t.id(), t))
        .collect();
    let stored: HashMap<TrackId, curria::features::AudioFeatures> = library
        .features()
        .all()?
        .into_iter()
        .map(|(id, _v, f)| (id, f))
        .collect();
    let with_human_tempo: Vec<TrackId> = LabRepository::new(library.db().conn())
        .tempo_reference()?
        .into_iter()
        .map(|r| r.track_id)
        .collect();

    // The population: labelled, analysed, and reported pulseless. This is the
    // subset the stored features cannot separate, so it is the only subset on
    // which a new feature's claim can be tested.
    let mut population: Vec<(TrackId, Group)> = Vec::new();
    for (id, features) in &stored {
        if features.has_pulse() {
            continue;
        }
        let Some(track) = tracks.get(id) else {
            continue;
        };
        let Some(label) = library
            .catalog()
            .labels_for(*id)?
            .into_iter()
            .find(|l| l.is_positive())
            .map(|l| l.name)
        else {
            continue;
        };
        let group = match label.as_str() {
            "STILL" => Group::Still,
            "FLOWING" if with_human_tempo.contains(id) => Group::FlowingMissedBeat,
            "FLOWING" => Group::Flowing,
            _ => continue,
        };
        population.push((track.id(), group));
    }
    // Sorted so a re-run measures the same tracks in the same order.
    population.sort_by_key(|(id, _)| *id);

    if population.is_empty() {
        bail!("no pulseless labelled tracks found; run `analyze` first");
    }
    eprintln!(
        "Probing {} pulseless labelled tracks ({} STILL, {} FLOWING, {} FLOWING with a \
         human tempo held out)...",
        population.len(),
        population
            .iter()
            .filter(|(_, g)| *g == Group::Still)
            .count(),
        population
            .iter()
            .filter(|(_, g)| *g == Group::Flowing)
            .count(),
        population
            .iter()
            .filter(|(_, g)| *g == Group::FlowingMissedBeat)
            .count()
    );

    // Candidates and incumbents share one row per track, so redundancy between
    // the two sets can be measured rather than guessed at.
    let measured: Vec<(Group, Vec<Option<f64>>)> = population
        .par_iter()
        .filter_map(|(id, group)| {
            let path = tracks[id].path();
            match measure(Path::new(path)) {
                Ok(mut values) => {
                    // The incumbents come from the database rather than being
                    // recomputed, so the comparison is against exactly what the
                    // classifier would see today.
                    let f = &stored[id];
                    values.extend([
                        Some(f.onset_rate as f64),
                        Some(f.hpss_ratio as f64),
                        Some(f.attack_sharpness as f64),
                        Some(f.beat_confidence as f64),
                        Some(f.lufs as f64),
                        Some(f.crest_factor as f64),
                        Some(f.dynamic_range as f64),
                        Some(f.spectral_centroid as f64),
                        Some(f.spectral_flatness as f64),
                        Some(f.stereo_width as f64),
                    ]);
                    Some((*group, values))
                }
                Err(e) => {
                    eprintln!("  skipped {path}: {e:#}");
                    None
                }
            }
        })
        .collect();

    println!("# Stillness probe\n");
    println!(
        "Every figure below is STILL against FLOWING, on pulseless tracks only. AUC is\n\
         oriented so that > 0.5 means the feature reads higher on STILL. |AUC - 0.5| is\n\
         the whole story: 0.5 is useless, 1.0 would be a perfect split.\n"
    );

    println!("## Candidates\n");
    report(CANDIDATES, 0, &measured);

    println!("\n## Incumbents, for comparison\n");
    report(CONTROLS, CANDIDATES.len(), &measured);

    println!("\n## Held-out group: pulseless FLOWING carrying a human tempo\n");
    println!(
        "  These are probable detection failures rather than still music. A stillness\n  \
         feature should place them with FLOWING; if it places them with STILL, it is\n  \
         measuring the estimator's blind spot rather than the music.\n"
    );
    report_missed_beat(CANDIDATES, 0, &measured);

    // Redundancy. A feature that separates the labels well but only says what
    // an existing one already says earns nothing and costs a parameter, which
    // on 735 training examples is a real price (task 8.9).
    println!("\n## Correlation among the features worth keeping\n");
    println!(
        "  Pearson r over the {} tracks, candidates and incumbents together. A pair above\n  \
         0.8 is one feature wearing two names.\n",
        measured.len()
    );
    correlation_matrix(
        &[
            "flux_mean",
            "timbre_jitter",
            "chroma_jitter",
            "loud_jitter",
            "decay_time",
            "diffuseness",
            "beat_confidence",
            "onset_rate",
            "hpss_ratio",
            "crest_factor",
            "stereo_width",
            "lufs",
        ],
        &measured,
    );

    // Does the new material stack on the incumbents, or merely restate them?
    // Correlations hint at the answer; combining and re-scoring settles it.
    println!("\n## Do they stack?\n");
    println!(
        "  Each row standardizes its features over this population, orients them so\n  \
         higher means more STILL, averages them, and scores the result. Crude next to a\n  \
         fitted model, but it needs no training split and so cannot leak one.\n"
    );
    println!("  {:<52} {:>5} {:>7}", "feature set", "n", "AUC");
    for set in [
        &["hpss_ratio"][..],
        &["hpss_ratio", "beat_confidence", "onset_rate"][..],
        &["hpss_ratio", "beat_confidence", "onset_rate", "lufs"][..],
        &["decay_time"][..],
        &["decay_time", "timbre_jitter"][..],
        &["hpss_ratio", "beat_confidence", "onset_rate", "decay_time"][..],
        &[
            "hpss_ratio",
            "beat_confidence",
            "onset_rate",
            "decay_time",
            "timbre_jitter",
        ][..],
    ] {
        let (n, auc) = combined_auc(set, &measured);
        println!("  {:<52} {:>5} {:>7.3}", set.join(" + "), n, auc);
    }

    println!("\n## Coverage\n");
    for (i, name) in CANDIDATES.iter().enumerate() {
        let defined = measured.iter().filter(|(_, v)| v[i].is_some()).count();
        if defined < measured.len() {
            println!(
                "  {name:<18} defined on {defined} of {} tracks",
                measured.len()
            );
        }
    }
    println!(
        "  Features not listed are defined everywhere. Abstention is deliberate:\n  \
         a decay time with no onsets to measure, or a channel difference in a mono\n  \
         file, is absent rather than zero."
    );

    Ok(())
}

/// Score a set of features together, by averaging their standardized values.
///
/// Each feature is z-scored over this population and sign-corrected so that
/// higher means more STILL, then the mean of the available features is scored by
/// AUC. Tracks missing any member of the set are excluded, which is why `n` is
/// reported beside the result.
///
/// This is deliberately not a fitted model. A logistic regression on 272 tracks
/// with no held-out split would report its own training accuracy and flatter
/// every set equally; an unweighted mean cannot overfit, so the differences
/// between rows are attributable to the features rather than to the fit.
fn combined_auc(names: &[&str], measured: &[(Group, Vec<Option<f64>>)]) -> (usize, f64) {
    let indices: Vec<usize> = names.iter().filter_map(|n| index_of(n)).collect();

    // Standardization statistics and orientation, per feature, over both groups.
    let mut stats: Vec<(f64, f64, f64)> = Vec::new();
    for &i in &indices {
        let still = values_for(measured, i, Group::Still);
        let flowing = values_for(measured, i, Group::Flowing);
        let all: Vec<f64> = still.iter().chain(flowing.iter()).copied().collect();
        let sd = std_dev(&all);
        let sign = if mean(&still) >= mean(&flowing) {
            1.0
        } else {
            -1.0
        };
        stats.push((mean(&all), if sd > 0.0 { sd } else { 1.0 }, sign));
    }

    let score = |values: &[Option<f64>]| -> Option<f64> {
        let mut total = 0.0;
        for (slot, &(mean, sd, sign)) in indices.iter().zip(&stats) {
            let v = values[*slot]?;
            if !v.is_finite() {
                return None;
            }
            total += sign * (v - mean) / sd;
        }
        Some(total / indices.len() as f64)
    };

    let still: Vec<f64> = measured
        .iter()
        .filter(|(g, _)| *g == Group::Still)
        .filter_map(|(_, v)| score(v))
        .collect();
    let flowing: Vec<f64> = measured
        .iter()
        .filter(|(g, _)| *g == Group::Flowing)
        .filter_map(|(_, v)| score(v))
        .collect();

    if still.len() < 5 || flowing.len() < 5 {
        return (still.len() + flowing.len(), f64::NAN);
    }
    (still.len() + flowing.len(), auc(&still, &flowing))
}

/// Index of a named feature in a row, across both name lists.
fn index_of(name: &str) -> Option<usize> {
    CANDIDATES.iter().position(|n| *n == name).or_else(|| {
        CONTROLS
            .iter()
            .position(|n| *n == name)
            .map(|i| i + CANDIDATES.len())
    })
}

/// Print a lower-triangular Pearson correlation matrix over the named features.
fn correlation_matrix(names: &[&str], measured: &[(Group, Vec<Option<f64>>)]) {
    let indices: Vec<(usize, &str)> = names
        .iter()
        .filter_map(|n| index_of(n).map(|i| (i, *n)))
        .collect();

    print!("  {:<18}", "");
    for (_, name) in &indices {
        // Abbreviated so the matrix fits a terminal.
        print!("{:>7}", &name[..name.len().min(6)]);
    }
    println!();

    for (row, (i, name)) in indices.iter().enumerate() {
        print!("  {name:<18}");
        for (j, _) in indices.iter().take(row + 1) {
            let pairs: Vec<(f64, f64)> = measured
                .iter()
                .filter(|(g, _)| *g != Group::FlowingMissedBeat)
                .filter_map(|(_, v)| match (v[*i], v[*j]) {
                    (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Some((a, b)),
                    _ => None,
                })
                .collect();
            print!("{:>7.2}", pearson(&pairs));
        }
        println!();
    }
}

/// Pearson correlation over paired samples.
fn pearson(pairs: &[(f64, f64)]) -> f64 {
    if pairs.len() < 3 {
        return f64::NAN;
    }
    let n = pairs.len() as f64;
    let mx = pairs.iter().map(|p| p.0).sum::<f64>() / n;
    let my = pairs.iter().map(|p| p.1).sum::<f64>() / n;
    let mut sxy = 0.0;
    let mut sxx = 0.0;
    let mut syy = 0.0;
    for (x, y) in pairs {
        sxy += (x - mx) * (y - my);
        sxx += (x - mx).powi(2);
        syy += (y - my).powi(2);
    }
    let denom = (sxx * syy).sqrt();
    if denom <= 0.0 { f64::NAN } else { sxy / denom }
}

/// Which side of the comparison a track sits on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Still,
    Flowing,
    /// Labelled FLOWING, reported pulseless, but carrying a tempo a human
    /// wrote — so probably a beat we missed rather than music without one.
    FlowingMissedBeat,
}

/// Names of the candidate measures, in the order [`measure`] returns them.
const CANDIDATES: &[&str] = &[
    "loud_jitter",
    "loud_drift",
    "timbre_jitter",
    "timbre_drift",
    "chroma_jitter",
    "chroma_drift",
    "decay_time",
    "diffuseness",
    "hf_decorrelation",
    "swell_strength",
    "swell_period",
    "ioi_cv",
    "flux_mean",
    "active_ratio",
];

/// Names of the stored features used as controls.
const CONTROLS: &[&str] = &[
    "onset_rate",
    "hpss_ratio",
    "attack_sharpness",
    "beat_confidence",
    "lufs",
    "crest_factor",
    "dynamic_range",
    "spectral_centroid",
    "spectral_flatness",
    "stereo_width",
];

/// Decode one file and compute every candidate over it.
///
/// Mirrors the real pass's decode loop rather than calling it, because the
/// candidates need the frame series and the raw channel pair, and the pass
/// deliberately returns neither.
fn measure(path: &Path) -> Result<Vec<Option<f64>>> {
    let mut decoder = WindowedDecoder::open(path)?;
    let info = decoder.info();
    let channels = info.channels.max(1);
    let mut resampler = StreamResampler::new(info.sample_rate, ANALYSIS_SAMPLE_RATE)
        .with_context(|| format!("cannot resample {}", path.display()))?;

    let mut frames = FrameCollector::new();
    let mut stereo = StereoStats::default();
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
    }
    converted.clear();
    resampler.finish(&mut converted)?;
    frames.push(&converted);

    let series = frames.finish();
    if series.frames == 0 {
        bail!("decoded to less than one analysis frame");
    }

    // Loudness in dB relative to the track's own 95th percentile, so nothing
    // below depends on how hot the file was mastered.
    let loudness = relative_loudness_db(&series);
    let active: Vec<usize> = (0..series.frames)
        .filter(|&i| loudness[i] > SILENCE_FLOOR_DB)
        .collect();
    if active.len() < 2 {
        bail!("no frames above the silence floor");
    }

    let active_loudness: Vec<f64> = active.iter().map(|&i| loudness[i]).collect();
    let log_centroid: Vec<f64> = active
        .iter()
        .map(|&i| (series.centroid[i].max(1.0) as f64).log2())
        .collect();

    let onsets = tempo::estimate(&series).onsets;

    Ok(vec![
        Some(jitter(&active_loudness)),
        Some(drift(&active_loudness)),
        Some(jitter(&log_centroid)),
        Some(drift(&log_centroid)),
        Some(chroma_jitter(&series, &active)),
        Some(chroma_drift(&series, &active)),
        decay_time(&loudness, &onsets),
        stereo.diffuseness(),
        stereo.hf_decorrelation(),
        swell(&loudness, &active).map(|(strength, _)| strength),
        swell(&loudness, &active).map(|(_, period)| period),
        ioi_cv(&onsets),
        Some(series.weighted_mean(&series.onset)),
        Some(active.len() as f64 / series.frames as f64),
    ])
}

/// Per-frame energy in dB, referenced to the track's 95th-percentile frame.
///
/// Referencing to a high percentile rather than the maximum keeps a single
/// clipped transient from setting the scale for the whole track.
fn relative_loudness_db(series: &FrameSeries) -> Vec<f64> {
    let mut sorted: Vec<f32> = series.energy.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let index = ((sorted.len() as f64 * 0.95) as usize).min(sorted.len() - 1);
    let reference = sorted[index].max(f32::MIN_POSITIVE) as f64;
    series
        .energy
        .iter()
        .map(|&e| 10.0 * ((e.max(f32::MIN_POSITIVE) as f64) / reference).log10())
        .collect()
}

/// Short-timescale variability: mean absolute change between adjacent frames.
///
/// 23 ms apart, so this is texture — the rustle of a busy mix against the
/// steadiness of a held chord.
fn jitter(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    values.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (values.len() - 1) as f64
}

/// Long-timescale variability: spread of [`DRIFT_WINDOW_SECS`] window means.
///
/// This is the measure a drone and a swelling pad differ on. Both are smooth
/// frame to frame, so both have low jitter; only the pad goes anywhere.
fn drift(values: &[f64]) -> f64 {
    let width = (DRIFT_WINDOW_SECS * FRAME_RATE).round() as usize;
    let means: Vec<f64> = values
        .chunks(width.max(1))
        .filter(|c| c.len() >= width / 2)
        .map(|c| c.iter().sum::<f64>() / c.len() as f64)
        .collect();
    std_dev(&means)
}

/// Frame-to-frame harmonic change: mean cosine distance between chroma vectors.
fn chroma_jitter(series: &FrameSeries, active: &[usize]) -> f64 {
    let mut total = 0.0;
    let mut n = 0usize;
    for pair in active.windows(2) {
        total += cosine_distance(chroma_at(series, pair[0]), chroma_at(series, pair[1]));
        n += 1;
    }
    if n == 0 { 0.0 } else { total / n as f64 }
}

/// Harmonic change over [`DRIFT_WINDOW_SECS`]: does the chord ever move?
///
/// A drone holds one pitch-class set for minutes and scores near zero; music
/// with a progression does not.
fn chroma_drift(series: &FrameSeries, active: &[usize]) -> f64 {
    let width = ((DRIFT_WINDOW_SECS * FRAME_RATE).round() as usize).max(1);
    let windows: Vec<Vec<f64>> = active
        .chunks(width)
        .filter(|c| c.len() >= width / 2)
        .map(|chunk| {
            let mut mean = vec![0.0; 12];
            for &i in chunk {
                for (m, v) in mean.iter_mut().zip(chroma_at(series, i)) {
                    *m += *v as f64;
                }
            }
            for m in &mut mean {
                *m /= chunk.len() as f64;
            }
            mean
        })
        .collect();
    if windows.len() < 2 {
        return 0.0;
    }
    windows
        .windows(2)
        .map(|w| cosine_distance_f64(&w[0], &w[1]))
        .sum::<f64>()
        / (windows.len() - 1) as f64
}

fn chroma_at(series: &FrameSeries, frame: usize) -> &[f32] {
    &series.chroma[frame * 12..(frame + 1) * 12]
}

fn cosine_distance(a: &[f32], b: &[f32]) -> f64 {
    let a: Vec<f64> = a.iter().map(|v| *v as f64).collect();
    let b: Vec<f64> = b.iter().map(|v| *v as f64).collect();
    cosine_distance_f64(&a, &b)
}

fn cosine_distance_f64(a: &[f64], b: &[f64]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f64 = a.iter().map(|x| x * x).sum::<f64>().sqrt();
    let nb: f64 = b.iter().map(|x| x * x).sum::<f64>().sqrt();
    if na <= 0.0 || nb <= 0.0 {
        return 0.0;
    }
    1.0 - (dot / (na * nb)).clamp(-1.0, 1.0)
}

/// Median time for energy to fall [`DECAY_DROP_DB`] after an onset.
///
/// Reverberance, in effect. Only measurable where events are sparse enough that
/// the tail is not buried by the next attack — which is exactly the material
/// this probe is about, so the measure degrades where it does not matter.
/// Abstains below [`MIN_ONSETS_FOR_DECAY`] usable events rather than reporting a
/// number it cannot support.
fn decay_time(loudness: &[f64], onsets: &[usize]) -> Option<f64> {
    let limit = (DECAY_MAX_SECS * FRAME_RATE).round() as usize;
    let mut decays: Vec<f64> = Vec::new();

    for (n, &onset) in onsets.iter().enumerate() {
        // Stop at the next onset: past it the energy is someone else's.
        let next = onsets.get(n + 1).copied().unwrap_or(loudness.len());
        let end = next.min(onset + limit).min(loudness.len());
        if end <= onset + 1 {
            continue;
        }
        let peak = loudness[onset..end]
            .iter()
            .copied()
            .fold(f64::MIN, f64::max);
        let target = peak - DECAY_DROP_DB;
        if let Some(offset) = loudness[onset..end].iter().position(|&v| v <= target) {
            decays.push(offset as f64 * FRAME_SECS);
        }
    }

    if decays.len() < MIN_ONSETS_FOR_DECAY {
        return None;
    }
    decays.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some(decays[decays.len() / 2])
}

/// Strongest periodicity in the loudness envelope between [`SWELL_MIN_SECS`] and
/// [`SWELL_MAX_SECS`], and its period.
///
/// This is the band the tempogram cannot see: everything slower than 40 BPM.
/// Returns the normalized autocorrelation peak, so 0 means the envelope has no
/// cycle at any of these periods — which is the expected answer for music that
/// drifts rather than breathes.
fn swell(loudness: &[f64], active: &[usize]) -> Option<(f64, f64)> {
    let envelope: Vec<f64> = active
        .chunks(SWELL_DECIMATION)
        .map(|c| c.iter().map(|&i| loudness[i]).sum::<f64>() / c.len() as f64)
        .collect();
    let rate = FRAME_RATE / SWELL_DECIMATION as f64;

    let min_lag = (SWELL_MIN_SECS * rate).round() as usize;
    let max_lag = ((SWELL_MAX_SECS * rate).round() as usize).min(envelope.len() / 2);
    if max_lag <= min_lag || envelope.len() < 4 {
        return None;
    }

    let mean = envelope.iter().sum::<f64>() / envelope.len() as f64;
    let centered: Vec<f64> = envelope.iter().map(|v| v - mean).collect();
    let energy: f64 = centered.iter().map(|v| v * v).sum();
    if energy <= 0.0 {
        return None;
    }

    let mut best = (0.0f64, 0.0f64);
    for lag in min_lag..=max_lag {
        let overlap = centered.len() - lag;
        let correlation: f64 = (0..overlap).map(|i| centered[i] * centered[i + lag]).sum();
        // Normalized by the overlapping span's own energy so short lags are not
        // favoured simply for having more terms.
        let norm: f64 = (0..overlap)
            .map(|i| centered[i] * centered[i])
            .sum::<f64>()
            .max(1e-12);
        let score = correlation / norm;
        if score > best.0 {
            best = (score, lag as f64 / rate);
        }
    }
    Some((best.0.clamp(0.0, 1.0), best.1))
}

/// Coefficient of variation of inter-onset intervals.
///
/// Metrical music repeats one interval and scores low; free-time and rubato
/// material scores high. Defined whenever there are enough events to have
/// intervals at all, which is why it can say something about tracks the tempo
/// stage declines to describe.
fn ioi_cv(onsets: &[usize]) -> Option<f64> {
    if onsets.len() < MIN_ONSETS_FOR_IOI {
        return None;
    }
    let intervals: Vec<f64> = onsets
        .windows(2)
        .map(|w| (w[1] - w[0]) as f64 * FRAME_SECS)
        .collect();
    let mean = intervals.iter().sum::<f64>() / intervals.len() as f64;
    if mean <= 0.0 {
        return None;
    }
    Some(std_dev(&intervals) / mean)
}

/// Channel-difference statistics, accumulated at the file's own sample rate.
///
/// Taken before any downmix, for the same reason `StereoCollector` is: the
/// difference between the channels is exactly what a downmix destroys.
#[derive(Default)]
struct StereoStats {
    channels: usize,
    /// Sums for the broadband correlation between left and right.
    ll: f64,
    rr: f64,
    lr: f64,
    /// The same, on first-differenced channels. Differencing is a 6 dB/octave
    /// high-pass, and reverb decorrelates the top of the spectrum first, so
    /// this is the more sensitive of the two.
    dll: f64,
    drr: f64,
    dlr: f64,
    prev: Option<(f32, f32)>,
}

impl StereoStats {
    fn push(&mut self, interleaved: &[f32], channels: usize) {
        self.channels = channels;
        if channels < 2 {
            return;
        }
        for frame in interleaved.chunks_exact(channels) {
            let (l, r) = (frame[0] as f64, frame[1] as f64);
            self.ll += l * l;
            self.rr += r * r;
            self.lr += l * r;
            if let Some((pl, pr)) = self.prev {
                let (dl, dr) = (l - pl as f64, r - pr as f64);
                self.dll += dl * dl;
                self.drr += dr * dr;
                self.dlr += dl * dr;
            }
            self.prev = Some((frame[0], frame[1]));
        }
    }

    /// One minus the broadband channel correlation. `None` for mono files,
    /// where the quantity does not exist — reporting zero would put every mono
    /// file at the "perfectly correlated" end of a scale it is not on.
    fn diffuseness(&self) -> Option<f64> {
        self.correlation(self.ll, self.rr, self.lr)
    }

    /// The same on high-passed channels, where reverb shows first.
    fn hf_decorrelation(&self) -> Option<f64> {
        self.correlation(self.dll, self.drr, self.dlr)
    }

    fn correlation(&self, xx: f64, yy: f64, xy: f64) -> Option<f64> {
        if self.channels < 2 {
            return None;
        }
        let denom = (xx * yy).sqrt();
        if denom <= 0.0 {
            return None;
        }
        Some(1.0 - (xy / denom).clamp(-1.0, 1.0))
    }
}

fn std_dev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() - 1) as f64).sqrt()
}

/// Score every named measure against the STILL/FLOWING split and print it,
/// strongest separation first.
fn report(names: &[&str], offset: usize, measured: &[(Group, Vec<Option<f64>>)]) {
    let mut rows: Vec<(f64, String)> = Vec::new();

    for (i, name) in names.iter().enumerate() {
        let i = i + offset;
        let still: Vec<f64> = values_for(measured, i, Group::Still);
        let flowing: Vec<f64> = values_for(measured, i, Group::Flowing);
        if still.len() < 5 || flowing.len() < 5 {
            continue;
        }
        let auc = auc(&still, &flowing);
        let d = cohens_d(&still, &flowing);
        rows.push((
            (auc - 0.5).abs(),
            format!(
                "  {:<18} {:>10.3} {:>10.3} {:>8.2} {:>7.3} {:>8.3}",
                name,
                mean(&still),
                mean(&flowing),
                d,
                auc,
                (auc - 0.5).abs()
            ),
        ));
    }

    rows.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    println!(
        "  {:<18} {:>10} {:>10} {:>8} {:>7} {:>8}",
        "feature", "STILL", "FLOWING", "d", "AUC", "|AUC-.5|"
    );
    for (_, line) in rows {
        println!("{line}");
    }
}

/// Print the held-out probable-detection-failures next to both real groups, so
/// a feature that merely tracks the estimator's blind spot is visible as such.
fn report_missed_beat(names: &[&str], offset: usize, measured: &[(Group, Vec<Option<f64>>)]) {
    println!(
        "  {:<18} {:>10} {:>10} {:>12}",
        "feature", "STILL", "FLOWING", "missed-beat"
    );
    for (i, name) in names.iter().enumerate() {
        let i = i + offset;
        let still = values_for(measured, i, Group::Still);
        let flowing = values_for(measured, i, Group::Flowing);
        let missed = values_for(measured, i, Group::FlowingMissedBeat);
        if still.len() < 5 || flowing.len() < 5 || missed.len() < 5 {
            continue;
        }
        println!(
            "  {:<18} {:>10.3} {:>10.3} {:>12.3}",
            name,
            mean(&still),
            mean(&flowing),
            mean(&missed)
        );
    }
}

fn values_for(measured: &[(Group, Vec<Option<f64>>)], index: usize, group: Group) -> Vec<f64> {
    measured
        .iter()
        .filter(|(g, _)| *g == group)
        .filter_map(|(_, v)| v[index])
        .filter(|v| v.is_finite())
        .collect()
}

fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// Standardized mean difference. Positive means higher on STILL.
fn cohens_d(a: &[f64], b: &[f64]) -> f64 {
    let (sa, sb) = (std_dev(a), std_dev(b));
    let pooled = (((a.len() - 1) as f64 * sa * sa + (b.len() - 1) as f64 * sb * sb)
        / (a.len() + b.len() - 2) as f64)
        .sqrt();
    if pooled <= 0.0 {
        return 0.0;
    }
    (mean(a) - mean(b)) / pooled
}

/// Probability that a randomly chosen STILL track scores above a randomly
/// chosen FLOWING one, ties counting a half.
///
/// Preferred to the *d* beside it because it makes no assumption about the
/// shape of either distribution, and several of these candidates are bounded or
/// heavily skewed.
fn auc(a: &[f64], b: &[f64]) -> f64 {
    let mut wins = 0.0f64;
    for x in a {
        for y in b {
            wins += match x.partial_cmp(y) {
                Some(std::cmp::Ordering::Greater) => 1.0,
                Some(std::cmp::Ordering::Equal) => 0.5,
                _ => 0.0,
            };
        }
    }
    wins / (a.len() * b.len()) as f64
}

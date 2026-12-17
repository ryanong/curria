//! Key estimation from the shared chroma series.
//!
//! # Method
//!
//! The chroma vectors from [`FrameSeries`] are averaged over windows of a few
//! seconds and each window's average is correlated against the 24 rotations of
//! a major and a minor key profile. The best-matching profile names the
//! window's key and the correlation is its confidence. Adjacent windows
//! agreeing on a key are merged into one [`KeySegment`], so a track that never
//! modulates carries one segment regardless of length.
//!
//! # Why profile correlation rather than a trained model
//!
//! Key profiles are the cheapest thing that works, and their failure mode is
//! the one this change wants: on material with no tonal centre the correlation
//! against every profile is low and roughly equal, which reports honestly as
//! low confidence rather than picking a winner. A trained classifier would
//! still emit a most-likely key for a taiko recording.
//!
//! # Why the profiles are Temperley's and not Krumhansl's
//!
//! Krumhansl-Schmuckler profiles come from probe-tone experiments and give the
//! tonic a very large weight, which makes them prone to naming whichever note
//! happens to be loudest — a problem on material with a sustained bass drone
//! under a moving harmony, of which this library has a lot. Temperley's revised
//! profiles are derived from note counts in scores and are flatter across the
//! scale degrees, which trades a little precision on clean single-key pop for
//! robustness on everything else.

use crate::features::audio_features::{KEY_THRESHOLD, KeySegment, Mode};
use crate::features::frames::{FRAME_RATE, FRAME_SECS, FrameSeries};

/// Resolution at which a key change can be placed, in seconds.
///
/// The track is cut into slices this long and each slice is named separately,
/// so a modulation is located to within one slice.
const SLICE_SECS: f64 = 4.0;

/// Span of audio a slice's key is read from, in seconds.
///
/// A slice is named from a window this wide centred on it, not from the slice
/// alone. Four seconds holds a chord or two, and a chord names itself: over a
/// I-IV-V-I in C, the I-IV halves read as C major and the V-I halves as G
/// major, and a key estimator that believed its slices would report a
/// modulation every two bars. Twelve seconds holds a whole phrase, which is
/// what it takes for a tonic to distinguish itself from a subdominant.
const CONTEXT_SECS: f64 = 12.0;

/// Minimum score for a slice to name a key at all.
///
/// Slices below this are treated as having no key rather than as voting for
/// their best guess, which keeps percussion breaks and silence from
/// manufacturing modulations.
const WINDOW_THRESHOLD: f32 = 0.55;

/// Shortest run of agreeing slices that counts as a key rather than a passing
/// harmony, in seconds.
///
/// Without this, a two-bar turnaround through the relative major would be
/// recorded as two modulations. It has to exceed [`CONTEXT_SECS`] by a couple
/// of slices, not merely equal it: an excursion is smeared over the context of
/// every slice that overlaps it, so an eight-second detour already produces a
/// run about as long as the context itself.
const MIN_SEGMENT_SECS: f64 = 20.0;

/// Temperley's revised Krumhansl-Schmuckler profile for major keys, indexed by
/// scale degree in semitones from the tonic.
const MAJOR_PROFILE: [f64; 12] = [5.0, 2.0, 3.5, 2.0, 4.5, 4.0, 2.0, 4.5, 2.0, 3.5, 1.5, 4.0];

/// Temperley's revised profile for minor keys.
const MINOR_PROFILE: [f64; 12] = [5.0, 2.0, 3.5, 4.5, 2.0, 4.0, 2.0, 4.5, 3.5, 2.0, 1.5, 4.0];

/// Everything the key stage produces.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    /// Key over time, as merged segments. Empty when nothing matched.
    pub sequence: Vec<KeySegment>,
    /// How well the track as a whole matched its best profile, in `[0, 1]`.
    pub confidence: f32,
    /// Overall mode, `None` when no key was detected.
    pub mode: Option<Mode>,
    /// Number of key changes across the track.
    pub modulation_count: u32,
}

/// Estimate key for one track.
pub fn estimate(series: &FrameSeries) -> Key {
    let profiles = Profiles::new();
    let windows = window_keys(series, &profiles);

    // Track-level confidence comes from the chroma averaged over the whole
    // track, not from averaging the per-window confidences. The distinction
    // matters on a modulating track: every window can match its own key
    // strongly while the track as a whole has no single tonal centre, and the
    // whole-track figure is the one that should gate `camelot()`.
    let (best, confidence) = match average_chroma(series, 0, series.frames) {
        Some(chroma) => profiles.best_match(&chroma),
        None => (None, 0.0),
    };

    let sequence = merge(&windows);
    let modulation_count = sequence.len().saturating_sub(1) as u32;
    let mode = if confidence >= KEY_THRESHOLD {
        best.map(|(_, major)| if major { Mode::Major } else { Mode::Minor })
    } else {
        // Below the threshold there is no key to have a mode. Reporting the
        // best-matching mode anyway would turn an abstention into an assertion.
        None
    };

    Key {
        sequence,
        confidence,
        mode,
        modulation_count,
    }
}

/// The 24 key profiles, pre-centred so matching is a correlation.
struct Profiles {
    /// `[key][pitch_class]`, keys ordered as 12 major then 12 minor.
    centred: [[f64; 12]; 24],
    /// Norm of each centred profile.
    norm: [f64; 24],
    /// Relative spread of a key profile: its standard deviation over its mean.
    ///
    /// This is the reference a chroma's own spread is measured against — see
    /// [`Profiles::tonal_weight`].
    tonal_ref: f64,
}

impl Profiles {
    fn new() -> Self {
        let mut centred = [[0.0f64; 12]; 24];
        let mut norm = [0.0f64; 24];
        for key in 0..24 {
            let (base, tonic) = if key < 12 {
                (&MAJOR_PROFILE, key)
            } else {
                (&MINOR_PROFILE, key - 12)
            };
            // Rotate the profile so its tonic lands on pitch class `tonic`.
            let mut rotated = [0.0f64; 12];
            for degree in 0..12 {
                rotated[(tonic + degree) % 12] = base[degree];
            }
            let mean = rotated.iter().sum::<f64>() / 12.0;
            for (slot, v) in centred[key].iter_mut().zip(rotated) {
                *slot = v - mean;
            }
            norm[key] = centred[key].iter().map(|v| v * v).sum::<f64>().sqrt();
        }
        // Every rotation has the same spread, so the first one speaks for all.
        let mean = MAJOR_PROFILE.iter().sum::<f64>() / 12.0;
        let sd = (centred[0].iter().map(|v| v * v).sum::<f64>() / 12.0).sqrt();
        Self {
            centred,
            norm,
            tonal_ref: sd / mean,
        }
    }

    /// How tonal a chroma is, in `[0, 1]`.
    ///
    /// Correlation is scale- and offset-free, which is what makes it a fair
    /// comparison between profiles but also what makes it useless on its own
    /// as a confidence: an almost perfectly flat chroma still has *some*
    /// shape, and the best of 24 rotations will fit that shape by chance.
    /// Measured here, white noise correlates with its best profile at 0.67 and
    /// a chromatic sweep at 0.52 — both above any threshold a real key would
    /// have to clear.
    ///
    /// What actually separates them is how far from flat the chroma is:
    /// relative spread is ~0.01 for noise and ~0.05 for a sweep against ~1.0
    /// for a cadence. Scaling the correlation by that spread, saturating at
    /// the spread of a key profile itself, gives a confidence that is high
    /// only when the chroma both has a shape and that shape is a key's.
    fn tonal_weight(&self, chroma: &[f64; 12]) -> f64 {
        let mean = chroma.iter().sum::<f64>() / 12.0;
        if mean <= 0.0 {
            return 0.0;
        }
        let sd = (chroma.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / 12.0).sqrt();
        (sd / mean / self.tonal_ref).min(1.0)
    }

    /// Best-matching key and its score, as `((tonic, major), score)`.
    ///
    /// The score is a Pearson correlation clamped into `[0, 1]` — a negative
    /// correlation means the chroma is the *opposite* shape to every key, which
    /// is no more a key than a zero correlation is — scaled by
    /// [`Profiles::tonal_weight`] so that a flat chroma cannot score highly
    /// just by fitting one rotation better than the other 23.
    fn best_match(&self, chroma: &[f64; 12]) -> (Option<(u8, bool)>, f32) {
        let mean = chroma.iter().sum::<f64>() / 12.0;
        let centred: Vec<f64> = chroma.iter().map(|v| v - mean).collect();
        let norm = centred.iter().map(|v| v * v).sum::<f64>().sqrt();
        if norm <= 0.0 {
            // A perfectly flat chroma — silence, or noise spread evenly across
            // every pitch class. No key, and no best guess.
            return (None, 0.0);
        }

        let mut best_key = 0usize;
        let mut best_score = f64::NEG_INFINITY;
        for key in 0..24 {
            if self.norm[key] <= 0.0 {
                continue;
            }
            let dot: f64 = centred
                .iter()
                .zip(&self.centred[key])
                .map(|(a, b)| a * b)
                .sum();
            let score = dot / (norm * self.norm[key]);
            if score > best_score {
                best_score = score;
                best_key = key;
            }
        }

        let score = (best_score.clamp(0.0, 1.0) * self.tonal_weight(chroma)) as f32;
        if score <= 0.0 {
            return (None, 0.0);
        }
        let tonic = (best_key % 12) as u8;
        let major = best_key < 12;
        (Some((tonic, major)), score)
    }
}

/// Mean chroma over a frame range, `None` when the range carries no energy.
///
/// Frames are weighted by their energy, so a silent passage inside the range
/// contributes nothing rather than contributing whatever the noise floor's
/// pitch-class distribution happens to be.
fn average_chroma(series: &FrameSeries, from: usize, to: usize) -> Option<[f64; 12]> {
    let mut sum = [0.0f64; 12];
    let mut weight = 0.0f64;
    for frame in from..to.min(series.frames) {
        let w = series.energy[frame] as f64;
        if w <= 0.0 {
            continue;
        }
        let base = frame * 12;
        for (slot, v) in sum.iter_mut().zip(&series.chroma[base..base + 12]) {
            *slot += *v as f64 * w;
        }
        weight += w;
    }
    if weight <= 0.0 {
        return None;
    }
    for v in &mut sum {
        *v /= weight;
    }
    Some(sum)
}

/// One window's verdict.
#[derive(Debug, Clone, Copy)]
struct WindowKey {
    start_secs: f32,
    end_secs: f32,
    /// `None` when the window matched nothing well enough to name a key.
    key: Option<(u8, bool)>,
    confidence: f32,
}

/// Name a key for each slice of the track.
///
/// The chroma each slice is named from is averaged over [`CONTEXT_SECS`]
/// centred on the slice, so neighbouring slices overlap. The slice keeps its
/// own bounds: the context decides *what* the key is, the slice decides
/// *where* it applies, and a modulation therefore lands within one slice of
/// where it happened rather than within one context.
fn window_keys(series: &FrameSeries, profiles: &Profiles) -> Vec<WindowKey> {
    let width = ((SLICE_SECS * FRAME_RATE).round() as usize).max(1);
    let pad = (((CONTEXT_SECS - SLICE_SECS).max(0.0) / 2.0 * FRAME_RATE).round()) as usize;
    let mut out = Vec::new();
    let mut start = 0usize;
    while start < series.frames {
        let end = (start + width).min(series.frames);
        let from = start.saturating_sub(pad);
        let to = (end + pad).min(series.frames);
        let (key, confidence) = match average_chroma(series, from, to) {
            Some(chroma) => profiles.best_match(&chroma),
            None => (None, 0.0),
        };
        out.push(WindowKey {
            start_secs: (start as f64 * FRAME_SECS) as f32,
            end_secs: (end as f64 * FRAME_SECS) as f32,
            key: if confidence >= WINDOW_THRESHOLD {
                key
            } else {
                None
            },
            confidence,
        });
        start = end;
    }
    out
}

/// Merge runs of slices agreeing on a key into segments.
///
/// Three steps, in this order:
///
/// 1. Adjacent slices naming the same key become one run.
/// 2. A short run sitting between two runs of the *same* key is spliced out
///    and its neighbours fused. This is what stops a passing chord from
///    counting as two modulations.
/// 3. What remains is held to [`MIN_SEGMENT_SECS`]; anything shorter is
///    dropped.
///
/// Splicing has to come before the length test rather than after it. An
/// excursion shortens the runs on either side of it, and on a track that
/// modulates rarely those neighbours can fall below the minimum themselves —
/// testing lengths first would drop all three runs and leave a track with a
/// perfectly clear key reporting none at all.
fn merge(windows: &[WindowKey]) -> Vec<KeySegment> {
    let mut runs: Vec<KeySegment> = Vec::new();
    for w in windows {
        let Some((tonic, major)) = w.key else {
            continue;
        };
        match runs.last_mut() {
            // Only extend across a genuinely contiguous window: a gap means
            // keyless material in between, which ends the run.
            Some(last)
                if last.tonic == tonic
                    && last.major == major
                    && (w.start_secs - last.end_secs).abs() < 1e-3 =>
            {
                // Confidence over a run is the mean weighted by duration, and
                // the run grows one window at a time, so this is an
                // incremental mean rather than a running sum.
                let old = (last.end_secs - last.start_secs) as f64;
                let new = (w.end_secs - w.start_secs) as f64;
                last.confidence = ((last.confidence as f64 * old + w.confidence as f64 * new)
                    / (old + new)) as f32;
                last.end_secs = w.end_secs;
            }
            _ => runs.push(KeySegment {
                start_secs: w.start_secs,
                end_secs: w.end_secs,
                tonic,
                major,
                confidence: w.confidence,
            }),
        }
    }

    // Splice out short excursions between two runs of the same key, smallest
    // first, until none is left. Fusing one pair can make its result the
    // neighbour of another excursion, so this repeats rather than sweeping
    // once.
    loop {
        let victim = (1..runs.len().saturating_sub(1))
            .filter(|&i| {
                duration(&runs[i]) < MIN_SEGMENT_SECS
                    && runs[i - 1].tonic == runs[i + 1].tonic
                    && runs[i - 1].major == runs[i + 1].major
            })
            .min_by(|&a, &b| duration(&runs[a]).total_cmp(&duration(&runs[b])));
        let Some(i) = victim else { break };
        // The excursion's time is absorbed by the surrounding key — `fuse`
        // extends the previous run to the end of the following one — but its
        // confidence is not, since it was evidence for a different key.
        runs.remove(i);
        let next = runs.remove(i);
        fuse(&mut runs[i - 1], &next);
    }

    runs.retain(|s| duration(s) >= MIN_SEGMENT_SECS);

    // Dropping a run can leave two segments of the same key adjacent in the
    // sequence though not in time; fuse those too, so a keyless passage in
    // between is not reported as a modulation and back.
    let mut out: Vec<KeySegment> = Vec::new();
    for s in runs {
        match out.last_mut() {
            Some(last) if last.tonic == s.tonic && last.major == s.major => fuse(last, &s),
            _ => out.push(s),
        }
    }
    out
}

/// Length of a segment in seconds.
fn duration(s: &KeySegment) -> f64 {
    (s.end_secs - s.start_secs) as f64
}

/// Extend `last` to cover `next`, averaging confidence by duration.
fn fuse(last: &mut KeySegment, next: &KeySegment) {
    let old = duration(last);
    let new = duration(next);
    last.confidence =
        ((last.confidence as f64 * old + next.confidence as f64 * new) / (old + new)) as f32;
    last.end_secs = next.end_secs;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::audio_features::key_name;
    use crate::features::frames::{ANALYSIS_SAMPLE_RATE, FrameCollector};

    /// Frequency of a MIDI note.
    fn hz(midi: f64) -> f64 {
        440.0 * 2f64.powf((midi - 69.0) / 12.0)
    }

    /// Sum of sine tones, each with a couple of partials so the chroma is not
    /// a single unnaturally clean spike.
    fn tones(midi: &[f64], secs: f64) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f64;
        let n = (rate * secs) as usize;
        (0..n)
            .map(|i| {
                let t = i as f64 / rate;
                let mut v = 0.0;
                for &note in midi {
                    let f = hz(note);
                    v += (2.0 * std::f64::consts::PI * f * t).sin();
                    v += 0.3 * (2.0 * std::f64::consts::PI * f * 2.0 * t).sin();
                }
                (v / (midi.len() as f64 * 1.3)) as f32
            })
            .collect()
    }

    fn analyse(samples: &[f32]) -> Key {
        let mut c = FrameCollector::new();
        c.push(samples);
        estimate(&c.finish())
    }

    /// A I-IV-V-I progression in a key, two seconds per chord.
    ///
    /// A single triad is not enough to establish a key — C-E-G is the tonic of
    /// C major and the mediant of A minor equally — so the tests use a cadence.
    fn cadence(tonic: f64, major: bool, bars: usize) -> Vec<f32> {
        let third = if major { 4.0 } else { 3.0 };
        let chords: [[f64; 3]; 4] = [
            [tonic, tonic + third, tonic + 7.0],
            [tonic + 5.0, tonic + 5.0 + third, tonic + 12.0],
            [tonic + 7.0, tonic + 11.0, tonic + 14.0],
            [tonic, tonic + third, tonic + 7.0],
        ];
        let mut out = Vec::new();
        for _ in 0..bars {
            for chord in &chords {
                out.extend(tones(chord, 2.0));
            }
        }
        out
    }

    #[test]
    fn a_major_cadence_is_read_as_major() {
        // C major, MIDI 60 = C4.
        let key = analyse(&cadence(60.0, true, 4));
        assert!(
            key.confidence >= KEY_THRESHOLD,
            "a clean cadence scored only {}",
            key.confidence
        );
        assert_eq!(key.mode, Some(Mode::Major));
        let (tonic, major) = key.sequence[0].tonic_and_mode();
        assert_eq!(
            (tonic, major),
            (0, true),
            "read as {}",
            key_name(tonic, major)
        );
    }

    #[test]
    fn a_minor_cadence_is_read_as_minor() {
        // A minor, MIDI 57 = A3.
        let key = analyse(&cadence(57.0, false, 4));
        assert!(
            key.confidence >= KEY_THRESHOLD,
            "a clean cadence scored only {}",
            key.confidence
        );
        assert_eq!(key.mode, Some(Mode::Minor));
        let (tonic, major) = key.sequence[0].tonic_and_mode();
        assert_eq!(
            (tonic, major),
            (9, false),
            "read as {}",
            key_name(tonic, major)
        );
    }

    #[test]
    fn a_single_key_track_reports_one_segment_and_no_modulation() {
        // Four bars of eight seconds: 32 seconds in one key.
        let key = analyse(&cadence(60.0, true, 4));
        assert_eq!(key.sequence.len(), 1, "{:?}", key.sequence);
        assert_eq!(key.modulation_count, 0);
        // The segment spans the track rather than being chopped per slice.
        let span = key.sequence[0].end_secs - key.sequence[0].start_secs;
        assert!(span > 28.0, "one key over 32s came out as {span}s");
    }

    #[test]
    fn a_modulation_is_recorded_with_its_position() {
        // Four bars in C major, then four in E major — a long way round the
        // circle of fifths, so the two are not confusable.
        let mut samples = cadence(60.0, true, 4);
        let switch_at = samples.len() as f64 / ANALYSIS_SAMPLE_RATE as f64;
        samples.extend(cadence(64.0, true, 4));

        let key = analyse(&samples);
        assert_eq!(
            key.sequence.len(),
            2,
            "expected two keys, got {:?}",
            key.sequence
                .iter()
                .map(|s| key_name(s.tonic, s.major))
                .collect::<Vec<_>>()
        );
        assert_eq!(key.modulation_count, 1);
        assert_eq!(key.sequence[0].tonic, 0);
        assert_eq!(key.sequence[1].tonic, 4);
        // The boundary lands near the actual switch, within a window.
        assert!(
            (key.sequence[1].start_secs as f64 - switch_at).abs() < CONTEXT_SECS,
            "modulation placed at {}s, actual switch at {switch_at:.1}s",
            key.sequence[1].start_secs
        );
    }

    #[test]
    fn a_chromatic_sweep_asserts_no_key() {
        // Every pitch class equally represented: no tonal centre exists.
        let mut samples = Vec::new();
        for semitone in 0..48 {
            samples.extend(tones(&[60.0 + (semitone % 12) as f64], 1.0));
        }
        let key = analyse(&samples);
        assert!(
            key.confidence < KEY_THRESHOLD,
            "a chromatic sweep claimed a key at {}",
            key.confidence
        );
        assert_eq!(key.mode, None, "no key means no mode");
    }

    #[test]
    fn noise_asserts_no_key() {
        let mut rng: u32 = 0x1111_2222;
        let samples: Vec<f32> = (0..ANALYSIS_SAMPLE_RATE as usize * 40)
            .map(|_| {
                rng = rng.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((rng >> 8) as f32 / 16_777_216.0) * 2.0 - 1.0
            })
            .collect();
        let key = analyse(&samples);
        assert!(
            key.confidence < KEY_THRESHOLD,
            "white noise claimed a key at {}",
            key.confidence
        );
        assert_eq!(key.mode, None);
    }

    #[test]
    fn silence_asserts_no_key() {
        let key = analyse(&vec![0.0f32; ANALYSIS_SAMPLE_RATE as usize * 20]);
        assert_eq!(key.confidence, 0.0);
        assert_eq!(key.mode, None);
        assert!(key.sequence.is_empty());
        assert_eq!(key.modulation_count, 0);
    }

    #[test]
    fn a_passing_chord_is_not_a_modulation() {
        // Eight seconds of G major inside a C major track — two windows, below
        // the minimum segment length.
        let mut samples = cadence(60.0, true, 3);
        samples.extend(tones(&[67.0, 71.0, 74.0], 8.0));
        samples.extend(cadence(60.0, true, 3));

        let key = analyse(&samples);
        assert_eq!(
            key.modulation_count,
            0,
            "a passing chord became {} modulations: {:?}",
            key.modulation_count,
            key.sequence
                .iter()
                .map(|s| key_name(s.tonic, s.major))
                .collect::<Vec<_>>()
        );
        assert_eq!(key.sequence.len(), 1);
    }

    #[test]
    fn a_nearly_flat_chroma_scores_low_however_well_shaped_it_is() {
        // A chroma one part in a thousand away from flat, perturbed in exactly
        // the shape of C major: a perfect correlation over a distribution with
        // no tonal centre to speak of. This is what noise and percussion look
        // like, and the score has to stay far below the threshold for them.
        let profiles = Profiles::new();
        let mut chroma = [1.0f64; 12];
        for (slot, shape) in chroma.iter_mut().zip(profiles.centred[0]) {
            *slot += shape * 0.001;
        }
        let (best, score) = profiles.best_match(&chroma);
        assert_eq!(best, Some((0, true)), "the shape is C major's");
        assert!(
            score < 0.01,
            "an almost flat chroma scored {score} on a perfect correlation"
        );
    }

    #[test]
    fn every_profile_rotation_is_distinct() {
        // A mistake in the rotation arithmetic would make two keys identical
        // and silently halve the estimator's resolution.
        let profiles = Profiles::new();
        for a in 0..24 {
            for b in (a + 1)..24 {
                assert_ne!(
                    profiles.centred[a], profiles.centred[b],
                    "profiles {a} and {b} are the same"
                );
            }
        }
    }

    #[test]
    fn a_profile_matches_itself_best() {
        let profiles = Profiles::new();
        for key in 0..24 {
            let mut chroma = [0.0f64; 12];
            let (base, tonic) = if key < 12 {
                (&MAJOR_PROFILE, key)
            } else {
                (&MINOR_PROFILE, key - 12)
            };
            for degree in 0..12 {
                chroma[(tonic + degree) % 12] = base[degree];
            }
            let (best, score) = profiles.best_match(&chroma);
            assert_eq!(
                best,
                Some(((key % 12) as u8, key < 12)),
                "profile {key} matched something else"
            );
            assert!((score - 1.0).abs() < 1e-5, "self-match scored {score}");
        }
    }

    #[test]
    fn a_flat_chroma_matches_nothing() {
        let profiles = Profiles::new();
        let (best, score) = profiles.best_match(&[1.0; 12]);
        assert_eq!(best, None);
        assert_eq!(score, 0.0);
    }

    impl KeySegment {
        fn tonic_and_mode(&self) -> (u8, bool) {
            (self.tonic, self.major)
        }
    }
}

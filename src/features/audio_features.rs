//! The stored shape of one track's computed features.
//!
//! This module defines what an analysis pass produces and nothing about how it
//! is produced. The estimators in the sibling modules each fill in their own
//! part of [`AudioFeatures`].
//!
//! # Absence is `None`, never a number
//!
//! Every field that can be undefined is an `Option`, and an undefined field is
//! stored as SQL `NULL`. No field is ever given a default, a cohort mean, or a
//! magic value such as `0.0` or `-1.0` to stand in for "unknown". A track with
//! no pulse has an empty candidate list and `tempo_stability: None` — it does
//! not have a tempo of zero.
//!
//! That rule is the whole reason this change exists. The previous feature set
//! imputed a cohort-mean BPM for the 825 tracks with no BPM tag, which taught
//! the classifier to recognise "this track came from a source that writes BPM
//! tags" rather than anything about the audio. Consumers must branch on `None`,
//! which is exactly the friction that keeps a sentinel from creeping back in.

use serde::{Deserialize, Serialize};

/// One tempo hypothesis.
///
/// A track's candidates are a list rather than a single value because the
/// choice between 70 and 140 BPM is frequently not decidable from the audio —
/// it depends on what a listener counts as the beat. Collapsing it early
/// throws away information the classifier and the user can both use.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TempoCandidate {
    /// Beats per minute.
    pub bpm: f32,
    /// Relative strength of this hypothesis, in `(0, 1]`, with the strongest
    /// candidate at 1.0. Strengths are comparable within a track only.
    pub strength: f32,
    /// Integer ratio to the strongest candidate where one holds: `2` for a
    /// double-time reading, `-2` for half-time, `3`/`-3` for triplet
    /// relations, `1` for the strongest candidate itself.
    ///
    /// `None` means the candidate is metrically unrelated to the strongest one,
    /// which is what polyrhythmic material looks like. Making the relation
    /// explicit is what "octave relationships are represented rather than
    /// silently resolved" means in the stored record.
    pub octave_of_primary: Option<i8>,
}

/// A stretch of the track held to be in one key.
///
/// Stored as merged runs rather than per-window values: a track that never
/// leaves its key becomes one segment regardless of length, so a 71-minute
/// file does not carry 1800 redundant entries.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KeySegment {
    /// Start of the segment, in seconds from the beginning of the track.
    pub start_secs: f32,
    /// End of the segment, in seconds.
    pub end_secs: f32,
    /// Pitch class of the tonic, 0 = C through 11 = B.
    pub tonic: u8,
    /// `true` for major, `false` for minor.
    pub major: bool,
    /// How strongly the chroma over this segment matched the winning profile,
    /// in `[0, 1]`.
    pub confidence: f32,
}

/// Tonal mode over the track as a whole.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Major,
    Minor,
}

/// All computed features for one track.
///
/// Field groups match the integration groups in the change design, because
/// they are enabled as classifier inputs group by group and it should be
/// obvious from the type which group a field belongs to.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioFeatures {
    /// Seconds of audio the analysis actually covered.
    ///
    /// Not the container's duration: a track whose decode ends early is
    /// analysed over what decoded, and every rate feature is computed against
    /// this figure rather than the tag.
    pub analyzed_secs: f64,

    // ── Group 1: tempo ──────────────────────────────────────────────────
    /// Tempo hypotheses, strongest first. Empty when no pulse was found.
    pub tempo_candidates: Vec<TempoCandidate>,
    /// How strongly the track carries any periodic pulse at all, in `[0, 1]`.
    ///
    /// This is the field that conveys pulse absence. It is always defined,
    /// because "we looked and found very little" is a measurement, not a gap.
    pub beat_confidence: f32,
    /// How steady the pulse is, in `[0, 1]`: 1.0 for grid-locked, lower for
    /// material that drifts. `None` when there is no pulse to be steady.
    pub tempo_stability: Option<f32>,
    /// Detected onsets per second.
    pub onset_rate: f32,

    // ── Group 2: articulation ───────────────────────────────────────────
    /// Harmonic share of total energy, in `[0, 1]`. Above 0.5 is
    /// harmonic-dominant, below is percussive-dominant.
    pub hpss_ratio: f32,
    /// Mean rate of energy rise at onsets. Higher means sharper attacks.
    pub attack_sharpness: f32,
    /// Median time for energy to fall 10 dB after an onset, in seconds.
    ///
    /// Reverberance: how long a sound hangs in the room after it is made.
    /// `None` when the track has too few measurable decays for a median to
    /// describe it — a track with two onsets has no characteristic tail, and
    /// one event's decay is not the track's.
    pub decay_time: Option<f32>,

    // ── Group 3: dynamics ───────────────────────────────────────────────
    /// Integrated loudness, LUFS. Measured from the audio; `iTunNORM` and
    /// every other loudness tag are never consulted.
    pub lufs: f32,
    /// Peak-to-RMS ratio, in decibels.
    pub crest_factor: f32,
    /// Loudness range: the spread between the quiet and loud parts of the
    /// track, in decibels.
    pub dynamic_range: f32,

    // ── Group 4: key ────────────────────────────────────────────────────
    /// Key over time, as merged segments. Empty when no window matched a key
    /// profile well enough to report.
    pub key_sequence: Vec<KeySegment>,
    /// How strongly the track as a whole matched its best key profile, in
    /// `[0, 1]`. Always defined: low confidence is the answer for atonal and
    /// percussion-only material, rather than a key being asserted.
    pub key_confidence: f32,
    /// Overall mode, `None` when no key was detected.
    pub mode: Option<Mode>,
    /// Number of key changes across the track.
    pub modulation_count: u32,

    // ── Group 5: spectral ───────────────────────────────────────────────
    /// Energy-weighted mean spectral centroid, in hertz.
    pub spectral_centroid: f32,
    /// Energy-weighted mean spectral rolloff, in hertz.
    pub spectral_rolloff: f32,
    /// Energy-weighted mean spectral flatness, in `[0, 1]`.
    pub spectral_flatness: f32,
    /// Energy-weighted mean spectral bandwidth, in hertz.
    pub spectral_bandwidth: f32,
    /// Stereo decorrelation, in `[0, 1]`.
    ///
    /// Zero for a mono file rather than `None`: a mono file genuinely has no
    /// stereo width, which is a measurement and not a missing value.
    pub stereo_width: f32,
    /// Share of total energy below 200 Hz, in `[0, 1]`.
    pub low_end_energy: f32,
    /// Mean absolute change in log2 spectral centroid between adjacent audible
    /// frames, in octaves.
    ///
    /// Every other spectral field above is a mean over time and so discards
    /// all movement; this one measures only the movement. Held, sustained
    /// material barely shifts from frame to frame, busy material rustles.
    /// Always defined: a track with no audible frames has no changes to
    /// average, which sums to zero rather than being unknown.
    pub timbre_jitter: f32,
}

impl AudioFeatures {
    /// The strongest tempo hypothesis, if the track has one.
    pub fn primary_tempo(&self) -> Option<f32> {
        self.tempo_candidates.first().map(|c| c.bpm)
    }

    /// Whether the track carries a pulse worth reporting a tempo for.
    ///
    /// Both halves of the test matter: a track can score above the confidence
    /// threshold on broadband transients while no periodicity survives to
    /// become a candidate.
    pub fn has_pulse(&self) -> bool {
        !self.tempo_candidates.is_empty() && self.beat_confidence >= PULSE_THRESHOLD
    }

    /// The overall key, as pitch class and mode, if one was detected.
    ///
    /// Taken as the longest-running segment rather than the first: an intro in
    /// a related key should not name the track's key.
    pub fn overall_key(&self) -> Option<(u8, bool)> {
        self.key_sequence
            .iter()
            .max_by(|a, b| {
                let da = a.end_secs - a.start_secs;
                let db = b.end_secs - b.start_secs;
                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|s| (s.tonic, s.major))
    }

    /// Camelot wheel notation for the detected key, for harmonic mixing.
    ///
    /// `None` below [`KEY_THRESHOLD`]: Camelot exists to tell a user which
    /// tracks will mix, and offering a wheel position derived from a key the
    /// estimator is unsure of is worse than offering nothing.
    pub fn camelot(&self) -> Option<String> {
        if self.key_confidence < KEY_THRESHOLD {
            return None;
        }
        let (tonic, major) = self.overall_key()?;
        Some(camelot_of(tonic, major))
    }
}

/// Minimum [`AudioFeatures::beat_confidence`] for a track to count as pulsed.
///
/// This governs **display and filtering only**: a tempo below it is not shown
/// and not returned by a BPM filter, because a filter that matched it would be
/// matching a number we do not believe. It deliberately does *not* gate what the
/// classifier sees — `beat_confidence` is defined for every track and stays
/// informative below the cutoff, separating sustained from flowing material by
/// better than twice among tracks given no tempo at all. Gating model input on
/// it would discard that. See D18 in the change design.
///
/// Provisional, and deliberately not calibrated against labelled pulse and
/// no-pulse examples, because no such labels exist. It is validated instead by
/// checking that it separates the STILL folder — sustained, largely pulseless
/// material — from the rest of the library. Adjust it there, from measurement,
/// not here from taste.
///
/// Lowering it to 0.20 was considered and rejected: it would have satisfied an
/// abstention limit on the validation reference set while handing a fabricated
/// tempo to 14 STILL tracks instead of 3.
pub const PULSE_THRESHOLD: f32 = 0.3;

/// Minimum [`AudioFeatures::key_confidence`] for a key to be asserted.
pub const KEY_THRESHOLD: f32 = 0.5;

/// Camelot wheel position for a pitch class and mode.
///
/// The wheel is the circle of fifths renumbered so that adjacent numbers are a
/// fifth apart: 8B is C major, 9B is G major, and each number's A slot is the
/// relative minor of its B slot (8A is A minor, the relative minor of C).
///
/// So the number is the position of the key's *major* form on the circle of
/// fifths, and a minor key borrows the number of its relative major — which is
/// three semitones above its own tonic.
pub fn camelot_of(tonic: u8, major: bool) -> String {
    // Position on the circle of fifths, where C is 0, G is 1, D is 2 ...
    // Moving up a fifth is +7 semitones, and 7 is its own inverse mod 12
    // scaled: multiplying the semitone distance from C by 7 inverts the step.
    let relative_major = if major { tonic } else { (tonic + 3) % 12 };
    let fifths = (relative_major as u32 * 7) % 12;
    // C major is 8B, and each step round the circle is +1.
    let number = (fifths + 8 - 1) % 12 + 1;
    format!("{number}{}", if major { 'B' } else { 'A' })
}

/// The 12 pitch class names, sharps only, as Camelot and Open Key both use.
pub const PITCH_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// A key as `C maj` / `A min`, for display.
pub fn key_name(tonic: u8, major: bool) -> String {
    format!(
        "{} {}",
        PITCH_NAMES[(tonic % 12) as usize],
        if major { "maj" } else { "min" }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bare() -> AudioFeatures {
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

    #[test]
    fn camelot_anchors_match_the_wheel() {
        // The four positions everybody knows, plus the two extremes.
        assert_eq!(camelot_of(0, true), "8B", "C major");
        assert_eq!(camelot_of(9, false), "8A", "A minor");
        assert_eq!(camelot_of(7, true), "9B", "G major");
        assert_eq!(camelot_of(4, false), "9A", "E minor");
        assert_eq!(camelot_of(5, true), "7B", "F major");
        assert_eq!(camelot_of(2, false), "7A", "D minor");
    }

    #[test]
    fn every_wheel_position_is_hit_exactly_once() {
        let mut seen = std::collections::HashSet::new();
        for tonic in 0..12u8 {
            for major in [true, false] {
                assert!(
                    seen.insert(camelot_of(tonic, major)),
                    "{} collided",
                    key_name(tonic, major)
                );
            }
        }
        assert_eq!(seen.len(), 24);
    }

    #[test]
    fn relative_keys_share_a_wheel_number() {
        for tonic in 0..12u8 {
            let major = camelot_of(tonic, true);
            let relative_minor = camelot_of((tonic + 9) % 12, false);
            assert_eq!(
                major.trim_end_matches('B'),
                relative_minor.trim_end_matches('A'),
                "{} and its relative minor",
                key_name(tonic, true)
            );
        }
    }

    #[test]
    fn a_pulseless_track_reports_no_tempo_at_all() {
        let f = bare();
        assert!(!f.has_pulse());
        assert_eq!(f.primary_tempo(), None, "no fabricated tempo");
        assert_eq!(f.tempo_stability, None);
    }

    #[test]
    fn confident_pulse_needs_both_a_candidate_and_confidence() {
        let mut f = bare();
        f.beat_confidence = 0.9;
        assert!(!f.has_pulse(), "confidence alone is not a tempo");

        f.tempo_candidates.push(TempoCandidate {
            bpm: 128.0,
            strength: 1.0,
            octave_of_primary: Some(1),
        });
        assert!(f.has_pulse());
        assert_eq!(f.primary_tempo(), Some(128.0));
    }

    #[test]
    fn camelot_is_withheld_below_the_key_threshold() {
        let mut f = bare();
        f.key_sequence.push(KeySegment {
            start_secs: 0.0,
            end_secs: 300.0,
            tonic: 0,
            major: true,
            confidence: 0.9,
        });

        f.key_confidence = KEY_THRESHOLD - 0.01;
        assert_eq!(f.camelot(), None, "an unsure key gets no wheel position");

        f.key_confidence = KEY_THRESHOLD;
        assert_eq!(f.camelot().as_deref(), Some("8B"));
    }

    #[test]
    fn the_overall_key_is_the_longest_segment_not_the_first() {
        let mut f = bare();
        f.key_confidence = 0.8;
        // A short intro in F major, then most of the track in A minor.
        f.key_sequence.push(KeySegment {
            start_secs: 0.0,
            end_secs: 20.0,
            tonic: 5,
            major: true,
            confidence: 0.7,
        });
        f.key_sequence.push(KeySegment {
            start_secs: 20.0,
            end_secs: 300.0,
            tonic: 9,
            major: false,
            confidence: 0.8,
        });
        assert_eq!(f.overall_key(), Some((9, false)));
        assert_eq!(f.camelot().as_deref(), Some("8A"));
    }

    #[test]
    fn the_record_round_trips_through_json() {
        let mut f = bare();
        f.tempo_candidates = vec![
            TempoCandidate {
                bpm: 128.0,
                strength: 1.0,
                octave_of_primary: Some(1),
            },
            TempoCandidate {
                bpm: 64.0,
                strength: 0.4,
                octave_of_primary: Some(-2),
            },
            TempoCandidate {
                bpm: 97.3,
                strength: 0.2,
                octave_of_primary: None,
            },
        ];
        f.mode = Some(Mode::Minor);
        let json = serde_json::to_string(&f).unwrap();
        assert_eq!(serde_json::from_str::<AudioFeatures>(&json).unwrap(), f);
    }
}

//! The classifier's feature vector: the matching and tagging embeddings plus
//! standardized computed audio features.
//!
//! Three rules govern everything here, and all three exist because of what the
//! previous change had to remove.
//!
//! **No substituted values.** A feature that is undefined for a track
//! contributes nothing — it is encoded as zero *after* centering, which is the
//! centre of the distribution only by accident of arithmetic and is accompanied
//! by an explicit `*_defined` column wherever absence is possible. Nothing is
//! ever filled from a cohort mean, a neighbouring track, or a tag.
//!
//! **Tempo is encoded as overlapping bands, not as a scalar.** Its relation to
//! this library's labels is a bump rather than a slope: 60% of STACATO sits in
//! the 120–130 BPM band and the bands either side are 39% and 12% STACATO. A
//! linear head fed one standardized log-tempo scalar would find almost nothing
//! and the group would be dropped as useless. See D18 in the change design.
//!
//! **Standardization statistics are fit on the training split and persisted.**
//! Fitting them on the full dataset leaks the held-out distribution into
//! training; recomputing them at classification time would apply a different
//! transform than the one the weights were learned under.

use serde::{Deserialize, Serialize};

use crate::embedding::{self, MATCHING_DIM, TAGGING_DIM};
use crate::features::stats::quantile;
use crate::features::{AudioFeatures, Mode};

/// Number of overlapping tempo bands.
///
/// Seven bands over one octave puts a centre every 1.104× — close enough to the
/// 10 BPM resolution the label structure shows up at (D18) without giving a
/// 735-example training split more tempo parameters than it can fit.
pub const TEMPO_BASES: usize = 7;

/// Bottom of the folded tempo range, in BPM. Tempo folds into
/// `[TEMPO_FOLD_LOW, 2 × TEMPO_FOLD_LOW)`.
///
/// 70 rather than the more obvious 80: of the 632 tracks given a tempo, 95 read
/// at 140 or above, and a [80, 160) fold would leave a 159.8 BPM double-time
/// reading of an 80 BPM track exactly where it was.
pub const TEMPO_FOLD_LOW: f32 = 70.0;

/// Width of each tempo band, in octaves of tempo.
///
/// Set at 0.63 of the 1/7-octave spacing, so a track sitting between two
/// centres still activates both at 0.28 rather than falling into a gap.
const TEMPO_BASIS_SIGMA: f32 = 0.09;

/// Standardized values are clipped to this many scale units either side of
/// centre.
///
/// A 4294-second ambient track and a 110-second edit produce genuinely
/// different feature distributions, and one 30-sigma outlier in a 735-row
/// training set can otherwise steer a linear head on its own. Clipping bounds
/// that influence without discarding the track or pretending its value is
/// normal.
const CLAMP: f32 = 5.0;

/// How a column's values are brought onto a common scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scaling {
    /// Mean and standard deviation. For values that are already bounded and
    /// roughly symmetric — ratios in `[0, 1]`, confidences, LUFS.
    Standard,
    /// Median and a normalized inter-quartile range. For the heavy-tailed
    /// ones: rates, durations, and anything measured in hertz, where a handful
    /// of tracks sit orders of magnitude from the rest.
    Robust,
    /// Left exactly as produced.
    ///
    /// Used for the tempo bands, the mode one-hot and the `*_defined`
    /// indicators, where zero already means "no evidence" and centering the
    /// column would turn that into a value like any other — reintroducing, in
    /// a subtler form, the imputation this whole change exists to remove.
    Raw,
}

/// One scalar input to the linear head.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column {
    pub name: &'static str,
    pub scaling: Scaling,
}

const fn col(name: &'static str, scaling: Scaling) -> Column {
    Column { name, scaling }
}

/// The feature families, integrated into the classifier one at a time so that
/// a change in accuracy can be attributed to one of them (D8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureGroup {
    /// Tempo bands, `beat_confidence`, `onset_rate`.
    Tempo,
    /// `hpss_ratio`, `attack_sharpness`.
    Articulation,
    /// `lufs`, `crest_factor`, `dynamic_range`.
    Dynamics,
    /// `key_confidence`, mode, `modulation_count`.
    Key,
    /// Spectral shape and `stereo_width`.
    Spectral,
    /// `decay_time`, `timbre_jitter` — the two survivors of the stillness
    /// probe (D16).
    Stillness,
}

/// The groups the shipped classifier is trained over.
///
/// Set from the held-out measurements in task group 8 rather than by
/// preference: a group that did not improve held-out accuracy is removed from
/// here and kept only for search and display. The measured effect of each is
/// recorded in D20 of the change design, so a later reader can see what was
/// dropped and why rather than rediscovering it.
///
/// The verdict (D20): tempo alone cleared the bar. It is the only group whose
/// held-out gain survived averaging over split seeds — +1.3 pp overall and
/// +1.1 pp in-scope on the 10-seed run — and the only one D18 predicted from
/// mechanism rather than hope. The other five were within split noise,
/// trending negative (spectral, key), flat (articulation, stillness), or
/// positive only through the `lufs` loudness-war confound D17 flagged (dynamics).
/// They remain stored for search and display.
pub const RETAINED_GROUPS: &[FeatureGroup] = &[FeatureGroup::Tempo];

/// Names of the tempo band columns, in order.
const TEMPO_BASIS_COLUMNS: [Column; TEMPO_BASES] = [
    col("tempo_band_0", Scaling::Raw),
    col("tempo_band_1", Scaling::Raw),
    col("tempo_band_2", Scaling::Raw),
    col("tempo_band_3", Scaling::Raw),
    col("tempo_band_4", Scaling::Raw),
    col("tempo_band_5", Scaling::Raw),
    col("tempo_band_6", Scaling::Raw),
];

impl FeatureGroup {
    /// Every group, in integration order.
    #[cfg(any(test, feature = "lab"))]
    pub const ALL: [FeatureGroup; 6] = [
        FeatureGroup::Tempo,
        FeatureGroup::Articulation,
        FeatureGroup::Dynamics,
        FeatureGroup::Key,
        FeatureGroup::Spectral,
        FeatureGroup::Stillness,
    ];

    /// A stable identifier for this group, used in the feature-layout
    /// descriptor persisted with the model (task 5.1).
    pub fn name(&self) -> &'static str {
        match self {
            FeatureGroup::Tempo => "tempo",
            FeatureGroup::Articulation => "articulation",
            FeatureGroup::Dynamics => "dynamics",
            FeatureGroup::Key => "key",
            FeatureGroup::Spectral => "spectral",
            FeatureGroup::Stillness => "stillness",
        }
    }

    /// The columns this group contributes, in order.
    pub fn columns(&self) -> Vec<Column> {
        match self {
            FeatureGroup::Tempo => {
                let mut columns = TEMPO_BASIS_COLUMNS.to_vec();
                columns.push(col("beat_confidence", Scaling::Standard));
                columns.push(col("onset_rate", Scaling::Robust));
                columns
            }
            FeatureGroup::Articulation => vec![
                col("hpss_ratio", Scaling::Standard),
                col("attack_sharpness", Scaling::Robust),
            ],
            FeatureGroup::Dynamics => vec![
                col("lufs", Scaling::Standard),
                col("crest_factor", Scaling::Robust),
                col("dynamic_range", Scaling::Robust),
            ],
            // The tonic is deliberately absent. This taxonomy is about
            // articulation, and whether a track is in F# or in C says nothing
            // about it; twelve one-hot columns on 735 training examples would
            // be twelve opportunities to memorise an artist's preferred key.
            // Mode and how often the key moves are the parts that describe the
            // music rather than the transposition.
            FeatureGroup::Key => vec![
                col("key_confidence", Scaling::Standard),
                col("mode_major", Scaling::Raw),
                col("mode_minor", Scaling::Raw),
                col("modulation_count", Scaling::Robust),
            ],
            FeatureGroup::Spectral => vec![
                col("spectral_centroid", Scaling::Robust),
                col("spectral_rolloff", Scaling::Robust),
                col("spectral_flatness", Scaling::Standard),
                col("spectral_bandwidth", Scaling::Robust),
                col("stereo_width", Scaling::Standard),
                col("low_end_energy", Scaling::Standard),
            ],
            FeatureGroup::Stillness => vec![
                col("decay_time", Scaling::Robust),
                col("decay_time_defined", Scaling::Raw),
                col("timbre_jitter", Scaling::Robust),
            ],
        }
    }

    /// This group's raw values for one track, in the same order as
    /// [`Self::columns`].
    ///
    /// `None` means the feature is undefined for this track. It is the
    /// standardizer's job to encode that as no-evidence, and no caller may
    /// substitute anything for it.
    pub fn values(&self, f: &AudioFeatures) -> Vec<Option<f32>> {
        match self {
            FeatureGroup::Tempo => {
                let mut values: Vec<Option<f32>> = tempo_bands(reported_tempo(f))
                    .into_iter()
                    .map(Some)
                    .collect();
                values.push(Some(f.beat_confidence));
                values.push(Some(f.onset_rate));
                values
            }
            FeatureGroup::Articulation => {
                vec![Some(f.hpss_ratio), Some(f.attack_sharpness)]
            }
            FeatureGroup::Dynamics => {
                vec![Some(f.lufs), Some(f.crest_factor), Some(f.dynamic_range)]
            }
            FeatureGroup::Key => vec![
                Some(f.key_confidence),
                Some(match f.mode {
                    Some(Mode::Major) => 1.0,
                    _ => 0.0,
                }),
                Some(match f.mode {
                    Some(Mode::Minor) => 1.0,
                    _ => 0.0,
                }),
                Some(f.modulation_count as f32),
            ],
            FeatureGroup::Spectral => vec![
                Some(f.spectral_centroid),
                Some(f.spectral_rolloff),
                Some(f.spectral_flatness),
                Some(f.spectral_bandwidth),
                Some(f.stereo_width),
                Some(f.low_end_energy),
            ],
            FeatureGroup::Stillness => vec![
                f.decay_time,
                Some(if f.decay_time.is_some() { 1.0 } else { 0.0 }),
                Some(f.timbre_jitter),
            ],
        }
    }
}

/// The tempo the encoder is allowed to see.
///
/// Gated on [`AudioFeatures::has_pulse`] exactly as display and filtering are,
/// so a BPM the analysis pass does not believe never reaches a tempo band. The
/// classifier still learns from the track: `beat_confidence` is defined for
/// every one of them and separates sustained from flowing material even down
/// here, below the cutoff (D18).
fn reported_tempo(f: &AudioFeatures) -> Option<f32> {
    f.has_pulse().then(|| f.primary_tempo()).flatten()
}

/// Fold a tempo into `[TEMPO_FOLD_LOW, 2 × TEMPO_FOLD_LOW)` by halving or
/// doubling.
///
/// A track heard at 160 BPM and the same track heard at 80 are one musical
/// fact, and which of the two an estimator reports is close to arbitrary — 11
/// of the 12 tracks this library called 145 BPM or faster are exactly twice
/// their reference. Unfolded they land in the wrong band and actively degrade
/// the structure the bands exist to capture. The stored candidate list is left
/// unfolded (D2): this happens when the vector is built, not when the record is
/// written, so the ambiguity stays inspectable.
pub fn fold_tempo(bpm: f32) -> f32 {
    if !bpm.is_finite() || bpm <= 0.0 {
        return bpm;
    }
    let mut folded = bpm;
    while folded >= 2.0 * TEMPO_FOLD_LOW {
        folded /= 2.0;
    }
    while folded < TEMPO_FOLD_LOW {
        folded *= 2.0;
    }
    folded
}

/// Activation of each tempo band for a track.
///
/// All zeros when the track has no reported tempo: "no evidence in any tempo
/// band", which is what a pulseless track actually tells us, and which no
/// amount of downstream arithmetic can turn back into a number.
///
/// The bands wrap. Folded tempo lives on a circle — 139 BPM and 71 BPM are a
/// hair apart musically, being 139 and 142 — so band distance is measured the
/// short way round, and the first and last bands are neighbours rather than
/// edges where a track can fall off.
pub fn tempo_bands(bpm: Option<f32>) -> [f32; TEMPO_BASES] {
    let mut bands = [0.0f32; TEMPO_BASES];
    let Some(bpm) = bpm.filter(|b| b.is_finite() && *b > 0.0) else {
        return bands;
    };

    // Position within the octave, in [0, 1).
    let octave = (fold_tempo(bpm) / TEMPO_FOLD_LOW).log2().rem_euclid(1.0);
    for (index, band) in bands.iter_mut().enumerate() {
        let centre = index as f32 / TEMPO_BASES as f32;
        let mut distance = (octave - centre).abs();
        if distance > 0.5 {
            distance = 1.0 - distance;
        }
        *band = (-(distance * distance) / (2.0 * TEMPO_BASIS_SIGMA * TEMPO_BASIS_SIGMA)).exp();
    }
    bands
}

/// Per-column centre and scale, fit on a training split and persisted with the
/// model weights.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FeatureStandardizer {
    /// Which groups are enabled, in order. Persisted so a reloaded model
    /// rebuilds exactly the vector it was trained on.
    pub groups: Vec<FeatureGroup>,
    /// Value subtracted from each column before scaling.
    pub centers: Vec<f32>,
    /// Value each centered column is divided by. Never zero.
    pub scales: Vec<f32>,
    /// How many tracks the statistics were fit on, for the record.
    pub fit_n: usize,
}

impl FeatureStandardizer {
    /// Fit statistics over the training tracks only.
    ///
    /// `training` must exclude every held-out track. Passing the full library
    /// here is the leak D5 exists to prevent, and nothing downstream can detect
    /// it after the fact.
    pub fn fit(groups: &[FeatureGroup], training: &[AudioFeatures]) -> Self {
        let columns = columns_of(groups);
        let mut centers = vec![0.0f32; columns.len()];
        let mut scales = vec![1.0f32; columns.len()];

        // Column-major view of the training values, skipping undefined ones:
        // an undefined value is not a data point and must not pull the centre.
        let rows: Vec<Vec<Option<f32>>> = training.iter().map(|f| raw_values(groups, f)).collect();

        for (index, column) in columns.iter().enumerate() {
            if column.scaling == Scaling::Raw {
                continue;
            }
            let mut values: Vec<f32> = rows
                .iter()
                .filter_map(|row| row[index])
                .filter(|v| v.is_finite())
                .collect();
            if values.is_empty() {
                continue;
            }
            let (center, scale) = match column.scaling {
                Scaling::Standard => {
                    let mean = values.iter().sum::<f32>() / values.len() as f32;
                    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f32>()
                        / values.len() as f32;
                    (mean, variance.sqrt())
                }
                Scaling::Robust => {
                    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
                    let median = quantile(&values, 0.5);
                    // The IQR of a normal distribution is 1.349 standard
                    // deviations, so dividing by that puts a robust scale on
                    // the same footing as a standard deviation and the two
                    // kinds of column stay comparable in magnitude.
                    let iqr = quantile(&values, 0.75) - quantile(&values, 0.25);
                    (median, iqr / 1.349)
                }
                Scaling::Raw => unreachable!(),
            };
            centers[index] = center;
            // A constant column has no spread to divide by; leaving the scale
            // at 1 makes it a column of zeros rather than of infinities.
            scales[index] = if scale.is_finite() && scale > 1e-6 {
                scale
            } else {
                1.0
            };
        }

        Self {
            groups: groups.to_vec(),
            centers,
            scales,
            fit_n: training.len(),
        }
    }

    /// The columns this standardizer produces, in order.
    pub fn columns(&self) -> Vec<Column> {
        columns_of(&self.groups)
    }

    /// Number of computed-feature dimensions, excluding the embedding.
    pub fn dim(&self) -> usize {
        self.centers.len()
    }

    /// Standardize one track's computed features.
    ///
    /// An undefined value becomes 0.0 — no contribution to the linear head —
    /// and every column that can be undefined is paired with a `*_defined`
    /// indicator, so "no evidence" and "average" are distinguishable to the
    /// model rather than collapsing onto the same number.
    pub fn transform(&self, features: &AudioFeatures) -> Vec<f32> {
        let columns = self.columns();
        let values = raw_values(&self.groups, features);
        values
            .into_iter()
            .enumerate()
            .map(|(index, value)| match value {
                None => 0.0,
                Some(v) if !v.is_finite() => 0.0,
                Some(v) if columns[index].scaling == Scaling::Raw => v,
                Some(v) => ((v - self.centers[index]) / self.scales[index]).clamp(-CLAMP, CLAMP),
            })
            .collect()
    }
}

/// Columns for a set of groups, in order.
pub fn columns_of(groups: &[FeatureGroup]) -> Vec<Column> {
    groups.iter().flat_map(|g| g.columns()).collect()
}

/// Width of the embedding block every feature vector starts with: the
/// matching embedding's columns, then the tagging one's.
pub const EMBEDDING_BLOCK_DIM: usize = MATCHING_DIM + TAGGING_DIM;

/// A human- and machine-readable descriptor of the exact feature layout a
/// model was trained on (task 5.1/5.2).
///
/// Persisted alongside the weights so a model reloaded after the layout has
/// changed — either embedding, their version, enabled groups, or their column
/// order — can be detected and rejected rather than silently fed a vector it
/// was not trained to interpret.
pub fn feature_layout_descriptor(groups: &[FeatureGroup]) -> String {
    let mut parts = vec![
        format!("matching:{MATCHING_DIM}"),
        format!("tagging:{TAGGING_DIM}@v{}", embedding::VERSION),
    ];
    for group in groups {
        let columns: Vec<&str> = group.columns().iter().map(|c| c.name).collect();
        parts.push(format!("{}[{}]", group.name(), columns.join(",")));
    }
    parts.join("+")
}

/// Raw, unstandardized values for a set of groups, in column order.
fn raw_values(groups: &[FeatureGroup], features: &AudioFeatures) -> Vec<Option<f32>> {
    groups.iter().flat_map(|g| g.values(features)).collect()
}

/// Build the full classifier feature vector: matching ++ tagging ++
/// standardized computed features.
///
/// Both embeddings enter at the unit length they are stored at. Standardizing
/// their columns without scaling them back down was measured to throw away
/// most of what the tagging embedding adds.
///
/// No tag-derived value, and no indicator of whether a tag was present, may be
/// added here: tag availability in this library is determined by container
/// format, which correlates with the labels, so any such value is a provenance
/// shortcut rather than a musical feature.
///
/// `features` is `None` only when a track has no analysis row at all. That is a
/// coverage failure rather than a kind of track, so the computed block reads as
/// all-zero and the caller is expected to have warned; it must never be filled
/// from other tracks.
pub fn build_feature_vector(
    matching: &[f32],
    tagging: &[f32],
    features: Option<&AudioFeatures>,
    standardizer: &FeatureStandardizer,
) -> Vec<f32> {
    let mut vector = [matching, tagging].concat();
    match features {
        Some(f) => vector.extend(standardizer.transform(f)),
        None => vector.extend(std::iter::repeat_n(0.0, standardizer.dim())),
    }
    vector
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::{KeySegment, TempoCandidate};

    fn features(bpm: Option<f32>, beat_confidence: f32) -> AudioFeatures {
        AudioFeatures {
            analyzed_secs: 300.0,
            tempo_candidates: bpm
                .map(|b| {
                    vec![TempoCandidate {
                        bpm: b,
                        strength: 1.0,
                        octave_of_primary: Some(1),
                    }]
                })
                .unwrap_or_default(),
            beat_confidence,
            tempo_stability: bpm.map(|_| 0.9),
            onset_rate: 3.0,
            hpss_ratio: 0.7,
            attack_sharpness: 40.0,
            decay_time: Some(0.3),
            lufs: -14.0,
            crest_factor: 12.0,
            dynamic_range: 6.0,
            key_sequence: vec![KeySegment {
                start_secs: 0.0,
                end_secs: 300.0,
                tonic: 9,
                major: false,
                confidence: 0.8,
            }],
            key_confidence: 0.8,
            mode: Some(Mode::Minor),
            modulation_count: 1,
            spectral_centroid: 1800.0,
            spectral_rolloff: 5200.0,
            spectral_flatness: 0.12,
            spectral_bandwidth: 2100.0,
            stereo_width: 0.4,
            low_end_energy: 0.25,
            timbre_jitter: 0.2,
        }
    }

    /// Task 7.9. The central promise of the encoding: a track with no pulse
    /// reads as no evidence in every band, not as an average tempo.
    #[test]
    fn a_pulseless_track_activates_no_tempo_band() {
        let pulseless = features(None, 0.05);
        assert_eq!(tempo_bands(reported_tempo(&pulseless)), [0.0; TEMPO_BASES]);

        // And a candidate that failed the confidence threshold is no better
        // than no candidate at all.
        let unbelieved = features(Some(128.0), 0.05);
        assert_eq!(tempo_bands(reported_tempo(&unbelieved)), [0.0; TEMPO_BASES]);

        // Through the standardizer, fit on a cohort that mostly does have a
        // tempo — the one place a cohort mean could plausibly leak in.
        let cohort: Vec<AudioFeatures> = (0..40)
            .map(|i| features(Some(100.0 + i as f32), 0.8))
            .collect();
        let standardizer = FeatureStandardizer::fit(&[FeatureGroup::Tempo], &cohort);
        let encoded = standardizer.transform(&pulseless);
        assert_eq!(
            &encoded[..TEMPO_BASES],
            &[0.0; TEMPO_BASES],
            "a cohort of pulsed tracks must not fill in a pulseless one's bands"
        );
    }

    /// Task 7.10. Octave folding is what makes the bands describe a metre
    /// rather than an estimator's arbitrary choice of which pulse to count.
    #[test]
    fn a_double_time_reading_encodes_like_its_half() {
        for bpm in [72.0f32, 88.0, 104.0, 127.0, 138.0] {
            let single = tempo_bands(Some(bpm));
            let double = tempo_bands(Some(bpm * 2.0));
            let quarter = tempo_bands(Some(bpm / 4.0));
            for i in 0..TEMPO_BASES {
                assert!(
                    (single[i] - double[i]).abs() < 1e-5,
                    "{bpm} and {} disagree in band {i}",
                    bpm * 2.0
                );
                assert!((single[i] - quarter[i]).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn folding_lands_every_tempo_in_one_octave() {
        for bpm in [35.0f32, 69.9, 70.0, 139.9, 140.0, 159.8, 184.6, 300.0] {
            let folded = fold_tempo(bpm);
            assert!(
                (TEMPO_FOLD_LOW..2.0 * TEMPO_FOLD_LOW).contains(&folded),
                "{bpm} folded to {folded}"
            );
        }
        // The case a [80, 160) fold would have missed entirely.
        assert!((fold_tempo(159.8) - 79.9).abs() < 1e-4);
    }

    /// The bands must overlap, or a track between two centres reads as nothing.
    #[test]
    fn neighbouring_bands_overlap_and_wrap() {
        // Midway between the first two centres, in log-tempo.
        let midpoint = TEMPO_FOLD_LOW * 2f32.powf(0.5 / TEMPO_BASES as f32);
        let bands = tempo_bands(Some(midpoint));
        assert!(bands[0] > 0.2 && bands[1] > 0.2, "{bands:?}");

        // 139 BPM sits just under the fold, which is the same musical place as
        // 70: the last band and the first must both see it.
        let bands = tempo_bands(Some(139.0));
        assert!(
            bands[0] > 0.1 && bands[TEMPO_BASES - 1] > 0.1,
            "the band circle must wrap, got {bands:?}"
        );
    }

    /// A 120–130 BPM track should light the band that D18 found to be 70%
    /// STACATO, and not one four steps away.
    #[test]
    fn the_strongest_band_tracks_the_tempo() {
        let peak = |bpm: f32| {
            let bands = tempo_bands(Some(bpm));
            bands
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.partial_cmp(b.1).unwrap())
                .map(|(i, _)| i)
                .unwrap()
        };
        assert_eq!(peak(70.5), 0);
        assert_eq!(peak(126.0), 6);
        assert_ne!(peak(126.0), peak(85.0));
    }

    /// Task 7.6. Statistics fit on a split must differ from statistics fit on
    /// everything — if they did not, the split would not be doing anything and
    /// held-out numbers would be quietly contaminated.
    #[test]
    fn statistics_fit_on_a_split_differ_from_statistics_fit_on_everything() {
        let mut all: Vec<AudioFeatures> = (0..100)
            .map(|i| {
                let mut f = features(Some(120.0), 0.8);
                f.onset_rate = i as f32 / 10.0;
                f.lufs = -30.0 + i as f32 / 5.0;
                f
            })
            .collect();
        // The held-out fifth carries the distribution's whole upper tail.
        let train: Vec<AudioFeatures> = all.drain(..80).collect();

        let groups = [FeatureGroup::Tempo, FeatureGroup::Dynamics];
        let on_train = FeatureStandardizer::fit(&groups, &train);
        let on_everything = FeatureStandardizer::fit(&groups, &[train.clone(), all].concat());

        assert_ne!(on_train.centers, on_everything.centers);
        assert_eq!(on_train.fit_n, 80);
        assert_eq!(on_everything.fit_n, 100);
    }

    /// Task 7.5, the serialization half: statistics must round-trip exactly,
    /// or a reloaded model applies a different transform than it was trained
    /// under and its predictions drift for reasons nothing reports.
    #[test]
    fn statistics_round_trip_through_json() {
        let cohort: Vec<AudioFeatures> = (0..30)
            .map(|i| features(Some(90.0 + i as f32), 0.7))
            .collect();
        let standardizer = FeatureStandardizer::fit(&FeatureGroup::ALL, &cohort);

        let json = serde_json::to_string(&standardizer).unwrap();
        let restored: FeatureStandardizer = serde_json::from_str(&json).unwrap();
        assert_eq!(standardizer, restored);

        let track = features(Some(128.0), 0.9);
        assert_eq!(standardizer.transform(&track), restored.transform(&track));
    }

    #[test]
    fn robust_columns_survive_an_outlier_that_would_swamp_a_mean() {
        let mut cohort: Vec<AudioFeatures> = (0..50)
            .map(|i| {
                let mut f = features(Some(120.0), 0.8);
                f.attack_sharpness = 40.0 + (i % 5) as f32;
                f
            })
            .collect();
        // One 4294-second drone with a pathological attack figure.
        cohort[0].attack_sharpness = 100_000.0;

        let standardizer = FeatureStandardizer::fit(&[FeatureGroup::Articulation], &cohort);
        let typical = features(Some(120.0), 0.8);
        let encoded = standardizer.transform(&typical);
        // Column 1 is `attack_sharpness`. Under a mean/σ fit the outlier would
        // drag every ordinary track to a near-identical tiny value.
        assert!(
            encoded[1].abs() > 0.1,
            "robust scaling should preserve ordinary variation, got {encoded:?}"
        );
        assert!(encoded[1].abs() <= CLAMP);
    }

    #[test]
    fn an_undefined_value_contributes_nothing_and_says_so() {
        let cohort: Vec<AudioFeatures> = (0..20)
            .map(|i| {
                let mut f = features(Some(120.0), 0.8);
                f.decay_time = Some(0.2 + i as f32 / 100.0);
                f
            })
            .collect();
        let standardizer = FeatureStandardizer::fit(&[FeatureGroup::Stillness], &cohort);

        let mut missing = features(Some(120.0), 0.8);
        missing.decay_time = None;
        let encoded = standardizer.transform(&missing);
        assert_eq!(encoded[0], 0.0, "no substituted decay time");
        assert_eq!(encoded[1], 0.0, "and the indicator says it is absent");

        let present = standardizer.transform(&features(Some(120.0), 0.8));
        assert_eq!(present[1], 1.0);
    }

    #[test]
    fn the_vector_is_matching_then_tagging_then_the_computed_block() {
        let cohort = vec![features(Some(120.0), 0.8)];
        let standardizer = FeatureStandardizer::fit(&FeatureGroup::ALL, &cohort);
        let matching = vec![0.5f32; 512];
        let tagging = vec![0.25f32; 1024];

        let vector = build_feature_vector(&matching, &tagging, Some(&cohort[0]), &standardizer);
        assert_eq!(&vector[..512], &matching[..]);
        assert_eq!(&vector[512..1536], &tagging[..]);
        assert_eq!(&vector[1536..], &standardizer.transform(&cohort[0])[..]);

        let unanalysed = build_feature_vector(&matching, &tagging, None, &standardizer);
        assert_eq!(unanalysed.len(), vector.len());
        assert!(unanalysed[1536..].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn the_layout_names_both_embeddings_and_their_version() {
        let layout = feature_layout_descriptor(&[FeatureGroup::Articulation]);

        assert_eq!(
            layout,
            format!(
                "matching:512+tagging:1024@v{}+articulation[hpss_ratio,attack_sharpness]",
                embedding::VERSION
            )
        );
    }

    #[test]
    fn column_names_are_unique_and_match_the_values() {
        let columns = columns_of(&FeatureGroup::ALL);
        let mut names: Vec<&str> = columns.iter().map(|c| c.name).collect();
        let total = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), total, "duplicate column name");

        for group in FeatureGroup::ALL {
            assert_eq!(
                group.columns().len(),
                group.values(&features(Some(120.0), 0.8)).len(),
                "{group:?} declares a different number of columns than values"
            );
        }
    }
}

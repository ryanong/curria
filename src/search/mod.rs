pub mod names;
pub mod query;
pub mod ranking;
pub mod search_library;

use crate::catalog::Track;
use crate::features::AudioFeatures;

/// A search result containing a track and its similarity to the wanted words.
#[derive(Debug)]
pub struct SearchResult {
    pub track: Track,
    /// `None` when the query only says what is unwanted. Unwanted sounds also
    /// affect the order, so scores may not fall steadily down the results.
    pub score: Option<f32>,
    /// Offset of the best-matching chunk, for section-level ranking.
    pub matched_offset_secs: Option<f64>,
}

/// How a track's chunk embeddings are pooled into a single score.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RankMode {
    /// Cosine similarity against the track-level mean embedding: "is this
    /// track, overall, like the query."
    MeanPool,
    /// Best single-chunk similarity: "does this track contain a moment like
    /// the query."
    MaxPool,
}

/// A tempo filter target.
///
/// Either a range `MIN-MAX` or a single value meaning ±2% of that value — the
/// same tolerance the tempo estimator was validated under (D14), so a filter
/// does not demand more precision than the estimator can deliver.
#[derive(Debug, Clone, PartialEq)]
pub struct TempoRange {
    pub min_bpm: f64,
    pub max_bpm: f64,
}

/// Filter tracks by metadata criteria.
///
/// Tempo, key (via Camelot), dynamics and pulse filters operate on computed
/// audio features, so their semantics are uniform across every track in the
/// library, except that a tempo the user set stands in for the computed one. `key` and `genre` remain tag-derived filters, because no computed
/// equivalent exists for them.
///
/// A track whose relevant computed feature is undefined is excluded from a
/// computed filter rather than matched against a substituted value: a
/// pulseless track has no tempo, and a tempo filter does not invent one for it.
#[derive(Default)]
pub struct SearchFilters {
    pub label: Option<String>,
    pub bpm_min: Option<f64>,
    pub bpm_max: Option<f64>,
    pub tempo: Option<TempoRange>,
    pub camelot: Option<String>,
    pub min_dynamics: Option<f64>,
    pub has_pulse: Option<bool>,
    pub key: Option<String>,
    pub genre: Option<String>,
}

impl SearchFilters {
    /// Whether a track passes the filters, given its computed features (if it
    /// has an analysis row) and the tempo the user set (if they did).
    pub fn matches(
        &self,
        track: &Track,
        computed: Option<&AudioFeatures>,
        chosen_bpm: Option<u32>,
    ) -> bool {
        if !self.matches_tempo(computed, chosen_bpm) {
            return false;
        }

        // Camelot filter on the computed key (9.2). A key the estimator is
        // unsure of has no wheel position, so it is excluded rather than
        // matched against a guessed one.
        if let Some(ref camelot) = self.camelot {
            let key = computed.and_then(|f| f.camelot());
            let Some(key) = key else {
                return false;
            };
            if !key.eq_ignore_ascii_case(camelot) {
                return false;
            }
        }

        // Minimum dynamic range, in dB (9.2).
        if let Some(min_dynamics) = self.min_dynamics {
            let Some(f) = computed else {
                return false;
            };
            if (f.dynamic_range as f64) < min_dynamics {
                return false;
            }
        }

        // Pulse presence (9.2). `--has-pulse false` selects sustained,
        // pulseless material; `true` selects tracks given a tempo.
        if let Some(want_pulse) = self.has_pulse {
            let Some(f) = computed else {
                return false;
            };
            if f.has_pulse() != want_pulse {
                return false;
            }
        }

        if let Some(ref key_filter) = self.key
            && track
                .tags
                .key
                .as_deref()
                .is_none_or(|k| k.to_uppercase() != key_filter.to_uppercase())
        {
            return false;
        }

        if let Some(ref genre_filter) = self.genre
            && track
                .tags
                .genre
                .as_deref()
                .is_none_or(|g| !g.to_lowercase().contains(&genre_filter.to_lowercase()))
        {
            return false;
        }

        true
    }

    /// The computed tempo is withheld below the pulse threshold, so a
    /// pulseless track the user set no tempo for is excluded rather than
    /// matched against a fabricated value.
    fn matches_tempo(&self, computed: Option<&AudioFeatures>, chosen_bpm: Option<u32>) -> bool {
        if self.bpm_min.is_none() && self.bpm_max.is_none() && self.tempo.is_none() {
            return true;
        }
        let measured = || {
            let features = computed.filter(|features| features.has_pulse())?;
            features.primary_tempo().map(f64::from)
        };
        let Some(bpm) = chosen_bpm.map(f64::from).or_else(measured) else {
            return false;
        };
        self.bpm_min.is_none_or(|min| bpm >= min)
            && self.bpm_max.is_none_or(|max| bpm <= max)
            && self
                .tempo
                .as_ref()
                .is_none_or(|range| (range.min_bpm..=range.max_bpm).contains(&bpm))
    }
}

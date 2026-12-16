pub mod search_library;

use std::collections::HashMap;

use anyhow::Context;

use crate::features::audio_features::key_name;
use crate::features::AudioFeatures;
use crate::embedding::encoder::cosine_similarity;
use crate::catalog::{Track, TrackId};
use crate::embedding::repository::TrackChunkEmbedding;

/// A search result containing a track and its similarity score.
#[derive(Debug)]
pub struct SearchResult {
    pub track: Track,
    pub score: f32,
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

/// Rank tracks by cosine similarity to a query embedding.
///
/// Reads track-level mean embeddings only, so no per-chunk rows are loaded.
///
/// Returns the top `limit` results sorted by descending similarity.
pub fn rank_by_similarity(
    query_embedding: &[f32],
    track_embeddings: &[(TrackId, Vec<f32>)],
    tracks: &[Track],
    limit: usize,
) -> Vec<SearchResult> {
    let scored: Vec<(TrackId, f32, Option<f64>)> = track_embeddings
        .iter()
        .map(|(id, emb)| (*id, cosine_similarity(query_embedding, emb), None))
        .collect();

    collect_top(scored, tracks, limit)
}

/// Rank tracks by the maximum cosine similarity achieved by any one of their
/// chunk embeddings, reporting the offset of the chunk that matched.
pub fn rank_by_max_pool(
    query_embedding: &[f32],
    chunk_embeddings: &[TrackChunkEmbedding],
    tracks: &[Track],
    limit: usize,
) -> Vec<SearchResult> {
    let mut best: HashMap<TrackId, (f32, f64)> = HashMap::new();

    for chunk in chunk_embeddings {
        let score = cosine_similarity(query_embedding, &chunk.embedding);
        let entry = best.entry(chunk.track_id).or_insert((f32::MIN, chunk.offset_secs));
        if score > entry.0 {
            *entry = (score, chunk.offset_secs);
        }
    }

    let scored: Vec<(TrackId, f32, Option<f64>)> = best
        .into_iter()
        .map(|(id, (score, offset))| (id, score, Some(offset)))
        .collect();

    collect_top(scored, tracks, limit)
}

fn collect_top(
    mut scored: Vec<(TrackId, f32, Option<f64>)>,
    tracks: &[Track],
    limit: usize,
) -> Vec<SearchResult> {
    // Sort by similarity descending, breaking ties on id so ordering is stable.
    scored.sort_by(|a, b| {
        b.1.partial_cmp(&a.1)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.0.cmp(&b.0))
    });

    scored
        .into_iter()
        .take(limit)
        .filter_map(|(id, score, matched_offset_secs)| {
            tracks.iter().find(|t| t.id() == id).map(|track| SearchResult {
                track: track.clone(),
                score,
                matched_offset_secs,
            })
        })
        .collect()
}

/// A tempo filter target, parsed from `--tempo`.
///
/// Either a range `MIN-MAX` or a single value meaning ±2% of that value — the
/// same tolerance the tempo estimator was validated under (D14), so a filter
/// does not demand more precision than the estimator can deliver.
#[derive(Debug, Clone, PartialEq)]
pub struct TempoRange {
    pub min_bpm: f64,
    pub max_bpm: f64,
}

/// Parse a `--tempo` argument into a range.
///
/// `"120-135"` becomes an inclusive band; `"128"` becomes `[125.4, 130.6]`
/// (±2%). A malformed value is an error, not a silently empty filter.
pub fn parse_tempo_range(spec: &str) -> anyhow::Result<TempoRange> {
    let spec = spec.trim();
    if spec.is_empty() {
        anyhow::bail!("--tempo requires a BPM value or a MIN-MAX range");
    }
    if let Some((min, max)) = spec.split_once('-') {
        let min: f64 = min.trim().parse().context("invalid --tempo minimum")?;
        let max: f64 = max.trim().parse().context("invalid --tempo maximum")?;
        if min <= 0.0 {
            anyhow::bail!("--tempo minimum must be positive");
        }
        if max < min {
            anyhow::bail!("--tempo range must be MIN-MAX with MIN ≤ MAX");
        }
        Ok(TempoRange {
            min_bpm: min,
            max_bpm: max,
        })
    } else {
        let bpm: f64 = spec.parse().context("invalid --tempo value")?;
        if bpm <= 0.0 {
            anyhow::bail!("--tempo must be positive");
        }
        let tolerance = bpm * 0.02;
        Ok(TempoRange {
            min_bpm: bpm - tolerance,
            max_bpm: bpm + tolerance,
        })
    }
}

/// Filter tracks by metadata criteria.
///
/// Tempo, key (via Camelot), dynamics and pulse filters operate on computed
/// audio features, so their semantics are uniform across every track in the
/// library. `key` and `genre` remain tag-derived filters, because no computed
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
    /// has an analysis row).
    pub fn matches(&self, track: &Track, computed: Option<&AudioFeatures>) -> bool {
        // Computed tempo filters (9.1/9.2). `bpm_min`/`bpm_max` read the
        // computed tempo, withheld below the pulse threshold, so a pulseless
        // track is excluded rather than matched against a fabricated value.
        if self.bpm_min.is_some() || self.bpm_max.is_some() || self.tempo.is_some() {
            let bpm = match computed {
                Some(f) if f.has_pulse() => f.primary_tempo(),
                _ => None,
            };
            let Some(bpm) = bpm else {
                return false;
            };
            let bpm = bpm as f64;
            if self.bpm_min.is_some_and(|min| bpm < min) {
                return false;
            }
            if self.bpm_max.is_some_and(|max| bpm > max) {
                return false;
            }
            if let Some(range) = &self.tempo {
                if bpm < range.min_bpm || bpm > range.max_bpm {
                    return false;
                }
            }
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

        if let Some(ref key_filter) = self.key {
            if track.tags.key.as_deref().is_none_or(|k| {
                k.to_uppercase() != key_filter.to_uppercase()
            }) {
                return false;
            }
        }

        if let Some(ref genre_filter) = self.genre {
            if track.tags.genre.as_deref().is_none_or(|g| {
                !g.to_lowercase().contains(&genre_filter.to_lowercase())
            }) {
                return false;
            }
        }

        true
    }
}

/// A human-readable description of a track's salient computed features, for
/// grounded match explanations.
///
/// Undefined features are omitted rather than reported with a substituted
/// value: a pulseless track contributes no tempo, and one with no confident
/// key contributes no key. What remains is the measurable description of the
/// track that a ranking score alone would hide.
pub fn explain_track(f: &AudioFeatures) -> String {
    let mut parts: Vec<String> = Vec::new();

    if f.has_pulse() {
        if let Some(bpm) = f.primary_tempo() {
            parts.push(format!("{bpm:.0} BPM"));
        }
    } else {
        parts.push("no pulse".to_string());
    }

    parts.push(format!("onset {:.1}/s", f.onset_rate));

    if let Some(camelot) = f.camelot() {
        if let Some((tonic, major)) = f.overall_key() {
            parts.push(format!("{camelot} ({})", key_name(tonic, major)));
        }
    }

    parts.push(format!("dyn range {:.1} dB", f.dynamic_range));
    parts.push(format!("{:.0}% harmonic", f.hpss_ratio * 100.0));

    parts.join(" · ")
}

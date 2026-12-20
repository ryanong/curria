//! Plain words for what a search understood and why each song matched.

use curria::Unwanted;
use curria::features::AudioFeatures;
use curria::search::query::ParsedQuery;

/// Below this harmonic share a song is mostly drums; above the other, mostly melody.
const MOSTLY_DRUMS: f32 = 0.4;
const MOSTLY_MELODY: f32 = 0.7;

/// What the query looked for, then one line per unwanted term.
pub fn interpretation(query: &str, unwanted: &[Unwanted]) -> Vec<String> {
    let wanted = ParsedQuery::parse(query).wanted;
    let looked_for = (!wanted.is_empty()).then(|| format!("Looked for \"{wanted}\""));
    looked_for
        .into_iter()
        .chain(unwanted.iter().map(unwanted_words))
        .collect()
}

fn unwanted_words(term: &Unwanted) -> String {
    match term {
        Unwanted::Sound(sound) => format!("songs with {sound} rank lower"),
        Unwanted::Tag(tag) | Unwanted::SoundTag(tag) => format!("songs tagged {tag} left out"),
    }
}

/// What one hit brings to its reason.
pub struct HitFacts<'a> {
    pub score: Option<f32>,
    pub computed: Option<&'a AudioFeatures>,
    /// The saved sound tags the song has.
    pub sound_tags: &'a [String],
}

/// A few words on why a song matched: how like the query it sounds, the
/// sound tags the query names that it has or lacks, then what its features
/// show. Undefined features are left out.
pub fn reason(query: &str, unwanted: &[Unwanted], hit: &HitFacts) -> String {
    let likeness = hit
        .score
        .map(|score| format!("{:.0}% like it", score.clamp(0.0, 1.0) * 100.0));
    let features = hit.computed.map(feature_words).unwrap_or_default();
    likeness
        .into_iter()
        .chain(sounds_named(query, hit.sound_tags))
        .chain(sounds_left_out(unwanted))
        .chain(features)
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The song's sound tags that share a word with what the query wants.
fn sounds_named(query: &str, sound_tags: &[String]) -> Vec<String> {
    let wanted = ParsedQuery::parse(query).wanted.to_lowercase();
    let wanted_words: Vec<&str> = wanted.split_whitespace().collect();
    sound_tags
        .iter()
        .filter(|tag| {
            tag.to_lowercase()
                .split_whitespace()
                .any(|word| wanted_words.contains(&word))
        })
        .cloned()
        .collect()
}

/// Unwanted sound tags: no hit has them, since they were left out.
fn sounds_left_out(unwanted: &[Unwanted]) -> Vec<String> {
    unwanted
        .iter()
        .filter_map(|term| match term {
            Unwanted::SoundTag(tag) => Some(format!("no {tag}")),
            Unwanted::Tag(_) | Unwanted::Sound(_) => None,
        })
        .collect()
}

fn feature_words(features: &AudioFeatures) -> Vec<String> {
    let pulse = if features.has_pulse() {
        features.primary_tempo().map(|bpm| format!("{bpm:.0} BPM"))
    } else {
        Some("no pulse".to_string())
    };
    [pulse, balance(features.hpss_ratio), features.camelot()]
        .into_iter()
        .flatten()
        .collect()
}

fn balance(harmonic_share: f32) -> Option<String> {
    if harmonic_share < MOSTLY_DRUMS {
        Some("mostly drums".to_string())
    } else if harmonic_share > MOSTLY_MELODY {
        Some("mostly melody".to_string())
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use curria::features::KeySegment;

    fn pulseless_drums() -> AudioFeatures {
        AudioFeatures {
            analyzed_secs: 300.0,
            tempo_candidates: Vec::new(),
            beat_confidence: 0.0,
            tempo_stability: None,
            onset_rate: 0.0,
            hpss_ratio: 0.2,
            attack_sharpness: 0.0,
            decay_time: None,
            lufs: -20.0,
            crest_factor: 10.0,
            dynamic_range: 5.0,
            key_sequence: vec![KeySegment {
                start_secs: 0.0,
                end_secs: 300.0,
                tonic: 9,
                major: false,
                confidence: 0.1,
            }],
            key_confidence: 0.1,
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
    fn unwanted_sound_is_shown_as_ranking_lower() {
        let unwanted = vec![Unwanted::Sound("vocal".into())];

        let lines = interpretation("warm tribal drums -vocal", &unwanted);

        assert_eq!(
            lines,
            vec![
                "Looked for \"warm tribal drums\"".to_string(),
                "songs with vocal rank lower".to_string(),
            ]
        );
    }

    #[test]
    fn unwanted_tag_is_shown_as_left_out() {
        let unwanted = vec![Unwanted::Tag("STILL".into())];

        let lines = interpretation("dark -still", &unwanted);

        assert_eq!(lines[1], "songs tagged STILL left out");
    }

    #[test]
    fn reason_leaves_out_undefined_tempo_and_unconfident_key() {
        let hit = HitFacts {
            score: Some(0.82),
            computed: Some(&pulseless_drums()),
            sound_tags: &[],
        };

        assert_eq!(
            reason("dark", &[], &hit),
            "82% like it · no pulse · mostly drums"
        );
    }

    #[test]
    fn reason_without_features_is_only_the_likeness() {
        let hit = HitFacts {
            score: Some(0.5),
            computed: None,
            sound_tags: &[],
        };

        assert_eq!(reason("dark", &[], &hit), "50% like it");
    }

    #[test]
    fn reason_names_the_drums_it_has_and_the_voice_it_lacks() {
        let sound_tags = ["tribal drums".to_string(), "piano".to_string()];
        let hit = HitFacts {
            score: Some(0.7),
            computed: None,
            sound_tags: &sound_tags,
        };
        let unwanted = [Unwanted::SoundTag("vocals".into())];

        let reason = reason("warm drums -vocals", &unwanted, &hit);

        assert_eq!(reason, "70% like it · tribal drums · no vocals");
    }
}

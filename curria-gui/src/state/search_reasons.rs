//! Plain words for what a search understood and why each song matched.

use curria::Unwanted;
use curria::features::{AudioFeatures, MusicalKey};
use curria::infra::config::KeyNotation;
use curria::search::query::ParsedQuery;
use curria::song_tempo::ShownBpm;

use super::RowKey;

/// Below this harmonic share a song is mostly drums; above the other, mostly melody.
const MOSTLY_DRUMS: f32 = 0.4;
const MOSTLY_MELODY: f32 = 0.7;

/// What a search looked for, and each term it left out with what that did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Interpretation {
    pub looking_for: Option<String>,
    pub leaving_out: Vec<LeftOut>,
}

/// One unwanted term, and what leaving it out did to names and to sounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    /// The term as the library read it: a tag's own name, or the word.
    pub term: String,
    /// `no vocal`.
    pub chip: String,
    /// `names with "vocal" left out`.
    pub names: String,
    /// `songs with vocal rank lower`.
    pub sounds: String,
}

impl Interpretation {
    pub fn is_empty(&self) -> bool {
        self.looking_for.is_none() && self.leaving_out.is_empty()
    }
}

pub fn interpretation(query: &str, unwanted: &[Unwanted]) -> Interpretation {
    let wanted = ParsedQuery::parse(query).wanted;
    Interpretation {
        looking_for: Some(wanted).filter(|wanted| !wanted.is_empty()),
        leaving_out: unwanted.iter().map(left_out).collect(),
    }
}

fn left_out(term: &Unwanted) -> LeftOut {
    match term {
        Unwanted::Sound(sound) => LeftOut {
            term: sound.clone(),
            chip: format!("no {sound}"),
            names: format!("names with \"{sound}\" left out"),
            sounds: format!("songs with {sound} rank lower"),
        },
        Unwanted::Tag(tag) | Unwanted::SoundTag(tag) => LeftOut {
            term: tag.clone(),
            chip: format!("no {tag}"),
            names: format!("songs tagged {tag} left out"),
            sounds: format!("songs tagged {tag} left out"),
        },
    }
}

/// `query` without the unwanted term `term`, matched ignoring case.
pub fn without_unwanted(query: &str, term: &str) -> String {
    let parsed = ParsedQuery::parse(query);
    let kept = parsed
        .unwanted
        .iter()
        .filter(|typed| typed.to_lowercase() != term.to_lowercase())
        .map(|typed| match typed.contains(char::is_whitespace) {
            true => format!("-\"{typed}\""),
            false => format!("-{typed}"),
        });
    std::iter::once(parsed.wanted)
        .chain(kept)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// What one hit brings to its reason.
pub struct HitFacts<'a> {
    pub score: Option<f32>,
    pub computed: Option<&'a AudioFeatures>,
    /// The BPM shown for it everywhere else.
    pub tempo: ShownBpm,
    /// The saved sound tags the song has.
    pub sound_tags: &'a [String],
}

/// Why a song matched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reason {
    /// `58% like it`, when it was scored.
    pub likeness: Option<String>,
    /// The sound tags the query names that it has or lacks, then what its
    /// features show.
    traits: Vec<String>,
    /// Its key, where curria is sure of it.
    key: Option<MusicalKey>,
}

impl Reason {
    /// How like the query it sounds, its traits, then its key as chosen.
    pub fn full(&self, notation: KeyNotation) -> String {
        let key = self.key.map(|key| RowKey::Known(key).words(notation));
        self.likeness
            .iter()
            .chain(&self.traits)
            .cloned()
            .chain(key)
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

/// Undefined features are left out.
pub fn reason(query: &str, unwanted: &[Unwanted], hit: &HitFacts) -> Reason {
    let likeness = hit
        .score
        .map(|score| format!("{:.0}% like it", score.clamp(0.0, 1.0) * 100.0));
    let features = hit
        .computed
        .map(|features| feature_words(features, hit.tempo))
        .unwrap_or_default();
    let traits = sounds_named(query, hit.sound_tags)
        .into_iter()
        .chain(sounds_left_out(unwanted))
        .chain(features)
        .collect();
    Reason {
        likeness,
        traits,
        key: hit.computed.and_then(AudioFeatures::sure_key),
    }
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

fn feature_words(features: &AudioFeatures, tempo: ShownBpm) -> Vec<String> {
    let tempo = Some(tempo.in_full()).filter(|words| !words.is_empty());
    [tempo, balance(features.hpss_ratio)]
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
    use curria::song_tempo::TempoSources;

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

        let understood = interpretation("warm tribal drums -vocal", &unwanted);

        assert_eq!(
            understood.leaving_out,
            [LeftOut {
                term: "vocal".into(),
                chip: "no vocal".into(),
                names: "names with \"vocal\" left out".into(),
                sounds: "songs with vocal rank lower".into(),
            }]
        );
    }

    #[test]
    fn stopping_leaving_out_takes_the_term_from_the_query() {
        assert_eq!(
            without_unwanted("warm drums -vocal -\"hand claps\"", "VOCAL"),
            "warm drums -\"hand claps\""
        );
    }

    #[test]
    fn unwanted_tag_is_shown_as_left_out() {
        let unwanted = vec![Unwanted::Tag("STILL".into())];

        let understood = interpretation("dark -still", &unwanted);

        assert_eq!(understood.leaving_out[0].chip, "no STILL");
    }

    #[test]
    fn reason_leaves_out_undefined_tempo_and_unconfident_key() {
        let hit = HitFacts {
            score: Some(0.82),
            computed: Some(&pulseless_drums()),
            tempo: ShownBpm::Ambient,
            sound_tags: &[],
        };

        assert_eq!(
            reason("dark", &[], &hit).full(KeyNotation::Camelot),
            "82% like it · Ambient · mostly drums"
        );
    }

    #[test]
    fn reason_says_the_bpm_shown_for_the_song() {
        let hit = HitFacts {
            score: None,
            computed: Some(&pulseless_drums()),
            tempo: ShownBpm::of(TempoSources {
                chosen: Some(71),
                ..Default::default()
            }),
            sound_tags: &[],
        };

        assert_eq!(
            reason("dark", &[], &hit).full(KeyNotation::Camelot),
            "71 BPM · mostly drums"
        );
    }

    #[test]
    fn reason_without_features_is_only_the_likeness() {
        let hit = HitFacts {
            score: Some(0.5),
            computed: None,
            tempo: ShownBpm::Ambient,
            sound_tags: &[],
        };

        assert_eq!(
            reason("dark", &[], &hit).full(KeyNotation::Camelot),
            "50% like it"
        );
    }

    #[test]
    fn reason_names_the_drums_it_has_and_the_voice_it_lacks() {
        let sound_tags = ["tribal drums".to_string(), "piano".to_string()];
        let hit = HitFacts {
            score: Some(0.7),
            computed: None,
            tempo: ShownBpm::Ambient,
            sound_tags: &sound_tags,
        };
        let unwanted = [Unwanted::SoundTag("vocals".into())];

        let reason = reason("warm drums -vocals", &unwanted, &hit);

        assert_eq!(
            reason.full(KeyNotation::Camelot),
            "70% like it · tribal drums · no vocals"
        );
    }

    #[test]
    fn likeness_stands_apart_from_the_rest_of_the_reason() {
        let hit = HitFacts {
            score: Some(0.58),
            computed: Some(&pulseless_drums()),
            tempo: ShownBpm::Ambient,
            sound_tags: &[],
        };

        let reason = reason("dark", &[], &hit);

        assert_eq!(reason.likeness.as_deref(), Some("58% like it"));
    }

    #[test]
    fn a_hit_with_no_score_has_a_reason_but_no_likeness() {
        let hit = HitFacts {
            score: None,
            computed: Some(&pulseless_drums()),
            tempo: ShownBpm::Ambient,
            sound_tags: &[],
        };

        let reason = reason("dark", &[], &hit);

        assert_eq!(reason.likeness, None);
        assert_eq!(reason.full(KeyNotation::Camelot), "Ambient · mostly drums");
    }

    #[test]
    fn reason_gives_a_sure_key_as_chosen() {
        let in_a_minor = AudioFeatures {
            key_confidence: 0.9,
            ..pulseless_drums()
        };
        let hit = HitFacts {
            score: None,
            computed: Some(&in_a_minor),
            tempo: ShownBpm::Ambient,
            sound_tags: &[],
        };

        let reason = reason("dark", &[], &hit);

        let ends_with = |notation| {
            reason
                .full(notation)
                .rsplit(" · ")
                .next()
                .unwrap()
                .to_string()
        };
        assert_eq!(ends_with(KeyNotation::Camelot), "8A");
        assert_eq!(ends_with(KeyNotation::Musical), "Am");
        assert_eq!(ends_with(KeyNotation::Both), "8A Am");
    }
}

//! How well a song fits after another, or between two: a fit from 0 to 100.
//!
//! Each fit is a weighted sum of four likenesses, each from 0 to 1: sound,
//! intensity, key and tempo. The weights are guesses, kept in one table to
//! tune against real sets.

use crate::sets::next_song::KeyFit;
use crate::sets::song_traits::SongTraits;

struct Weights {
    sound: f32,
    intensity: f32,
    key: f32,
    tempo: f32,
}

const WEIGHTS: Weights = Weights {
    sound: 0.45,
    intensity: 0.25,
    key: 0.15,
    tempo: 0.15,
};

/// What a likeness counts as when either song lacks the measure.
const UNKNOWN: f32 = 0.5;

/// Intensity apart, on its 0–100 scale, at which songs count as unalike.
const INTENSITY_SPREAD: f32 = 30.0;

/// Tempo apart, as a share, at which songs count as unalike.
const TEMPO_SPREAD: f32 = 0.08;

/// How alike `song` is to `after`, to play after it.
pub fn fit_after(after: &SongTraits, song: &SongTraits) -> u8 {
    as_percent(weighted(
        sound_likeness(after.sound.as_deref(), song.sound.as_deref()),
        curve_likeness(after, song),
        key_likeness(after, song),
        tempo_likeness(after.bpm, song.bpm),
    ))
}

/// How well `song` ends where `before` opens, to play before it.
pub fn fit_before(before: &SongTraits, song: &SongTraits) -> u8 {
    as_percent(join(song, before))
}

/// How well `song` opens where `after` ends and ends where `before` opens.
/// The weaker join counts as much as the two together, so a song that meets
/// only one side ranks low.
pub fn fit_between(after: &SongTraits, before: &SongTraits, song: &SongTraits) -> u8 {
    let into = join(after, song);
    let out_of = join(song, before);
    as_percent(0.5 * into.min(out_of) + 0.5 * (into + out_of) / 2.0)
}

/// How well `second` opens where `first` ends.
fn join(first: &SongTraits, second: &SongTraits) -> f32 {
    weighted(
        sound_likeness(first.ending.as_deref(), second.opening.as_deref()),
        level_likeness(first.ending_intensity(), second.opening_intensity()),
        key_likeness(first, second),
        tempo_likeness(first.bpm, second.bpm),
    )
}

fn weighted(sound: f32, intensity: f32, key: f32, tempo: f32) -> f32 {
    WEIGHTS.sound * sound
        + WEIGHTS.intensity * intensity
        + WEIGHTS.key * key
        + WEIGHTS.tempo * tempo
}

fn as_percent(score: f32) -> u8 {
    (score.clamp(0.0, 1.0) * 100.0).round() as u8
}

fn sound_likeness(a: Option<&[f32]>, b: Option<&[f32]>) -> f32 {
    let (Some(a), Some(b)) = (a, b) else {
        return UNKNOWN;
    };
    cosine(a, b).max(0.0)
}

fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norms =
        a.iter().map(|x| x * x).sum::<f32>().sqrt() * b.iter().map(|y| y * y).sum::<f32>().sqrt();
    if norms == 0.0 { 0.0 } else { dot / norms }
}

/// Likeness of the two intensity curves, part by part.
fn curve_likeness(a: &SongTraits, b: &SongTraits) -> f32 {
    let (Some(a), Some(b)) = (&a.intensity, &b.intensity) else {
        return UNKNOWN;
    };
    let apart = a
        .parts()
        .iter()
        .zip(b.parts())
        .map(|(x, y)| (x - y).abs())
        .sum::<f32>()
        / a.parts().len() as f32;
    (1.0 - apart / INTENSITY_SPREAD).max(0.0)
}

fn level_likeness(a: Option<f32>, b: Option<f32>) -> f32 {
    let (Some(a), Some(b)) = (a, b) else {
        return UNKNOWN;
    };
    (1.0 - (a - b).abs() / INTENSITY_SPREAD).max(0.0)
}

fn key_likeness(a: &SongTraits, b: &SongTraits) -> f32 {
    if a.key.is_none() || b.key.is_none() {
        return UNKNOWN;
    }
    match KeyFit::between(a.key, b.key) {
        KeyFit::Same => 1.0,
        KeyFit::Blends => 0.7,
        KeyFit::Apart => 0.0,
    }
}

/// Half and double time count as the same tempo.
fn tempo_likeness(a: Option<f32>, b: Option<f32>) -> f32 {
    let (Some(a), Some(b)) = (a, b) else {
        return UNKNOWN;
    };
    if a <= 0.0 || b <= 0.0 {
        return UNKNOWN;
    }
    let ratio = b / a;
    let apart = [ratio, ratio * 2.0, ratio / 2.0]
        .into_iter()
        .map(|r| r.ln().abs())
        .fold(f32::MAX, f32::min);
    (1.0 - apart / (1.0 + TEMPO_SPREAD).ln()).max(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::MusicalKey;
    use crate::features::intensity::{INTENSITY_PARTS, IntensityCurve};

    fn song(sound: [f32; 2], intensity: f32, key: &str, bpm: f32) -> SongTraits {
        SongTraits {
            sound: Some(sound.to_vec()),
            opening: Some(sound.to_vec()),
            ending: Some(sound.to_vec()),
            intensity: Some(IntensityCurve::new([intensity; INTENSITY_PARTS])),
            key: MusicalKey::read(key),
            bpm: Some(bpm),
        }
    }

    fn ends(opening: [f32; 2], ending: [f32; 2], key: &str) -> SongTraits {
        SongTraits {
            sound: None,
            opening: Some(opening.to_vec()),
            ending: Some(ending.to_vec()),
            intensity: None,
            key: MusicalKey::read(key),
            bpm: Some(120.0),
        }
    }

    #[test]
    fn a_near_copy_fits_after_better_than_a_different_song() {
        let ke_ahi = song([1.0, 0.0], 40.0, "8A", 120.0);
        let near_copy = song([0.99, 0.1], 41.0, "8A", 120.0);
        let different = song([0.0, 1.0], 80.0, "2B", 90.0);

        let (copy_fit, other_fit) = (
            fit_after(&ke_ahi, &near_copy),
            fit_after(&ke_ahi, &different),
        );

        assert!(
            copy_fit > 90 && copy_fit > other_fit,
            "{copy_fit} vs {other_fit}"
        );
    }

    #[test]
    fn double_time_counts_as_the_same_tempo() {
        assert_eq!(tempo_likeness(Some(70.0), Some(140.0)), 1.0);
    }

    #[test]
    fn an_ambient_song_neither_matches_nor_clashes_with_a_slow_one() {
        let ambient = tempo_likeness(Some(60.0), None);

        assert!(ambient < tempo_likeness(Some(60.0), Some(60.0)));
        assert!(ambient > tempo_likeness(Some(60.0), Some(80.0)));
    }

    #[test]
    fn a_song_ending_like_the_next_opens_fits_before_it_better_than_one_opening_like_it() {
        let ke_ahi = ends([1.0, 0.0], [0.0, 1.0], "8A");
        let leads_in = ends([0.0, 1.0], [1.0, 0.0], "8A");
        let opens_alike = ends([1.0, 0.0], [0.0, 1.0], "8A");

        let leading = fit_before(&ke_ahi, &leads_in);
        let alike = fit_before(&ke_ahi, &opens_alike);

        assert!(leading > alike, "{leading} vs {alike}");
    }

    #[test]
    fn a_song_meeting_both_ends_ranks_above_one_meeting_only_the_first() {
        let ke_ahi = ends([0.0, 1.0], [1.0, 0.0], "8A");
        let odo = ends([0.0, 1.0], [1.0, 0.0], "8A");
        let meets_both = ends([1.0, 0.0], [0.0, 1.0], "8A");
        let meets_first = ends([1.0, 0.0], [1.0, 0.0], "8A");

        let both = fit_between(&ke_ahi, &odo, &meets_both);
        let first = fit_between(&ke_ahi, &odo, &meets_first);

        assert!(both > first, "{both} vs {first}");
    }
}

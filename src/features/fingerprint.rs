//! An audio fingerprint of a song: the same recording gives a matching print
//! whatever its format, bitrate or tags. Computed here, never sent anywhere.

use rusty_chromaprint::{Configuration, Fingerprinter, match_fingerprints};

use crate::features::frames::ANALYSIS_SAMPLE_RATE;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint(pub Vec<u32>);

/// How much of two songs' audio lines up, and how closely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FingerprintMatch {
    /// Share of the shorter song covered by matching stretches, in `[0, 1]`.
    pub covered: f64,
    /// Mean difference over those stretches: 0 is identical, 32 unrelated.
    pub score: f64,
}

/// Highest score that still counts as the same recording. Re-encodes and
/// trimmed starts scored 1.7 or less in the spike.
const SAME_RECORDING_SCORE: f64 = 2.0;
/// Least share of the shorter song that must line up.
const SAME_RECORDING_COVERED: f64 = 0.9;

impl FingerprintMatch {
    pub fn is_same_recording(&self) -> bool {
        self.score <= SAME_RECORDING_SCORE && self.covered >= SAME_RECORDING_COVERED
    }
}

impl Fingerprint {
    pub fn compare(&self, other: &Fingerprint) -> FingerprintMatch {
        let segments = match_fingerprints(&self.0, &other.0, &configuration()).unwrap_or_default();
        let covered: usize = segments.iter().map(|s| s.items_count).sum();
        let weighted: f64 = segments
            .iter()
            .map(|s| s.score * s.items_count as f64)
            .sum();
        let shorter = self.0.len().min(other.0.len()).max(1);
        FingerprintMatch {
            covered: (covered as f64 / shorter as f64).min(1.0),
            score: if covered > 0 {
                weighted / covered as f64
            } else {
                32.0
            },
        }
    }

    pub fn to_blob(&self) -> Vec<u8> {
        self.0.iter().flat_map(|item| item.to_le_bytes()).collect()
    }

    pub fn from_blob(blob: &[u8]) -> Self {
        Self(
            blob.as_chunks::<4>()
                .0
                .iter()
                .map(|&bytes| u32::from_le_bytes(bytes))
                .collect(),
        )
    }
}

fn configuration() -> Configuration {
    Configuration::preset_test2()
}

/// Takes a fingerprint from the mono, analysis-rate stream of the pass.
pub struct FingerprintCollector {
    printer: Fingerprinter,
    samples: Vec<i16>,
}

impl FingerprintCollector {
    pub fn new() -> Self {
        let mut printer = Fingerprinter::new(&configuration());
        printer
            .start(ANALYSIS_SAMPLE_RATE, 1)
            .expect("the analysis rate and one channel are valid for the fingerprinter");
        Self {
            printer,
            samples: Vec::new(),
        }
    }

    pub fn push(&mut self, mono: &[f32]) {
        self.samples.clear();
        self.samples.extend(
            mono.iter()
                .map(|s| (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16),
        );
        self.printer.consume(&self.samples);
    }

    pub fn finish(mut self) -> Fingerprint {
        self.printer.finish();
        Fingerprint(self.printer.fingerprint().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A few chords that change, so the print has something to follow.
    fn chords(secs: f32, gain: f32) -> Vec<f32> {
        let rate = ANALYSIS_SAMPLE_RATE as f32;
        let notes = [
            [220.0, 277.2, 329.6],
            [196.0, 246.9, 293.7],
            [174.6, 220.0, 261.6],
        ];
        (0..(secs * rate) as usize)
            .map(|i| {
                let t = i as f32 / rate;
                let chord = notes[(t / 2.0) as usize % notes.len()];
                gain * chord
                    .iter()
                    .map(|f| (2.0 * std::f32::consts::PI * f * t).sin())
                    .sum::<f32>()
                    / 3.0
            })
            .collect()
    }

    fn print(samples: &[f32]) -> Fingerprint {
        let mut collector = FingerprintCollector::new();
        for block in samples.chunks(4096) {
            collector.push(block);
        }
        collector.finish()
    }

    #[test]
    fn the_same_audio_quieter_is_the_same_recording() {
        let loud = print(&chords(30.0, 0.8));
        let quiet = print(&chords(30.0, 0.4));

        assert!(
            loud.compare(&quiet).is_same_recording(),
            "{:?}",
            loud.compare(&quiet)
        );
    }

    #[test]
    fn different_music_is_not_the_same_recording() {
        let chords = print(&chords(30.0, 0.8));
        let rate = ANALYSIS_SAMPLE_RATE as f32;
        let sweep: Vec<f32> = (0..(30.0 * rate) as usize)
            .map(|i| {
                let t = i as f32 / rate;
                0.5 * (2.0 * std::f32::consts::PI * (100.0 + 40.0 * t) * t).sin()
            })
            .collect();

        assert!(!chords.compare(&print(&sweep)).is_same_recording());
    }

    fn fixture_print(name: &str) -> Fingerprint {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/audio")
            .join(name);
        crate::features::pass::analyze_file(&path)
            .unwrap()
            .fingerprint
    }

    #[test]
    fn a_song_re_encoded_in_other_formats_is_the_same_recording() {
        let mp3 = fixture_print("tone.mp3");

        for other in ["tone.m4a", "tone.flac"] {
            let found = mp3.compare(&fixture_print(other));
            assert!(found.is_same_recording(), "{other}: {found:?}");
        }
    }

    fn song_print(path: &str) -> Fingerprint {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(path);
        crate::features::pass::analyze_file(&path)
            .unwrap()
            .fingerprint
    }

    #[test]
    fn a_song_at_a_lower_bitrate_is_the_same_recording() {
        let found = song_print("intro.m4a").compare(&song_print("audio/intro_96k.m4a"));

        assert!(found.is_same_recording(), "{found:?}");
    }

    #[test]
    fn a_song_with_its_start_trimmed_is_the_same_recording() {
        let found = song_print("intro.m4a").compare(&song_print("audio/intro_trimmed.m4a"));

        assert!(found.is_same_recording(), "{found:?}");
    }

    #[test]
    fn a_song_is_not_the_same_recording_as_a_tone() {
        let found = song_print("intro.m4a").compare(&song_print("audio/tone.m4a"));

        assert!(!found.is_same_recording(), "{found:?}");
    }

    #[test]
    fn a_fixture_is_not_the_same_recording_as_other_music() {
        let found = fixture_print("tone.mp3").compare(&print(&chords(30.0, 0.8)));

        assert!(!found.is_same_recording(), "{found:?}");
    }

    #[test]
    fn a_print_survives_storage() {
        let original = print(&chords(10.0, 0.8));

        assert_eq!(Fingerprint::from_blob(&original.to_blob()), original);
    }
}

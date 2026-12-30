//! Whether two tracks are the same song: the same recording, at the same
//! length, that sounds the same.

use crate::embedding::vectors::cosine_similarity;
use crate::features::fingerprint::Fingerprint;

/// Most seconds two copies may differ by; more is an edit or another mix.
const LENGTH_TOLERANCE_SECS: f64 = 2.0;
/// Least listening likeness; an instrumental against its vocal scores up to
/// 0.98, and a faithful copy 0.998 or more.
const SAME_SOUND: f32 = 0.99;

/// What curria knows of a track's audio.
#[derive(Debug, Clone)]
pub struct SongPrint {
    pub fingerprint: Fingerprint,
    pub duration_secs: f64,
    /// Mean matching embedding.
    pub matching: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Same,
    /// The same recording by fingerprint, but they do not sound alike.
    Unclear,
    Different,
}

impl SongPrint {
    pub fn judge(&self, other: &SongPrint) -> Verdict {
        if (self.duration_secs - other.duration_secs).abs() > LENGTH_TOLERANCE_SECS {
            return Verdict::Different;
        }
        if !self
            .fingerprint
            .compare(&other.fingerprint)
            .is_same_recording()
        {
            return Verdict::Different;
        }
        if cosine_similarity(&self.matching, &other.matching) < SAME_SOUND {
            return Verdict::Unclear;
        }
        Verdict::Same
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::analyze_file;

    fn print_of(fixture: &str, duration_secs: f64, matching: [f32; 2]) -> SongPrint {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(fixture);
        SongPrint {
            fingerprint: analyze_file(&path).unwrap().fingerprint,
            duration_secs,
            matching: matching.to_vec(),
        }
    }

    #[test]
    fn a_re_encode_is_the_same_song() {
        let original = print_of("intro.m4a", 12.1, [1.0, 0.0]);
        let re_encode = print_of("audio/intro_96k.m4a", 12.1, [0.999, 0.045]);

        assert_eq!(original.judge(&re_encode), Verdict::Same);
    }

    #[test]
    fn an_instrumental_that_sounds_different_is_unclear() {
        let vocal = print_of("intro.m4a", 12.1, [1.0, 0.0]);
        let instrumental = print_of("audio/intro_96k.m4a", 12.1, [0.95, 0.312]);

        assert_eq!(vocal.judge(&instrumental), Verdict::Unclear);
    }

    #[test]
    fn an_edit_of_another_length_is_a_different_song() {
        let extended = print_of("intro.m4a", 102.1, [1.0, 0.0]);
        let edit = print_of("audio/intro_96k.m4a", 12.1, [1.0, 0.0]);

        assert_eq!(extended.judge(&edit), Verdict::Different);
    }

    #[test]
    fn another_recording_is_a_different_song() {
        let song = print_of("intro.m4a", 6.0, [1.0, 0.0]);
        let tone = print_of("audio/tone.m4a", 6.0, [1.0, 0.0]);

        assert_eq!(song.judge(&tone), Verdict::Different);
    }
}

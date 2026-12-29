//! The BPM shown for a song.

use crate::song_tempo::grade::{Grade, MeasuredTempo};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownTempo {
    pub bpm: f64,
}

impl ShownTempo {
    /// The file's BPM where it has one, otherwise a measured tempo that is
    /// sure or an estimate, rounded to a whole number.
    pub fn of(file_bpm: Option<f64>, measured: Option<&MeasuredTempo>) -> Option<Self> {
        if let Some(bpm) = file_bpm.filter(|bpm| *bpm > 0.0) {
            return Some(Self { bpm });
        }
        let measured = measured.filter(|tempo| tempo.grade != Grade::None)?;
        Some(Self {
            bpm: measured.bpm?.round(),
        })
    }

    /// As a whole number: "124".
    pub fn words(&self) -> String {
        self.bpm.round().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn measured(bpm: f64, grade: Grade) -> MeasuredTempo {
        MeasuredTempo {
            bpm: Some(bpm),
            grade,
        }
    }

    #[test]
    fn a_file_bpm_wins_over_a_measured_one() {
        let shown = ShownTempo::of(Some(124.0), Some(&measured(62.0, Grade::Sure)));

        assert_eq!(shown, Some(ShownTempo { bpm: 124.0 }));
    }

    #[test]
    fn without_a_file_bpm_the_measured_tempo_is_shown_with_no_mark() {
        let shown = ShownTempo::of(None, Some(&measured(84.3, Grade::Estimate))).unwrap();

        assert_eq!(shown.words(), "84");
    }

    #[test]
    fn a_tempo_graded_none_is_not_shown() {
        let none = MeasuredTempo {
            bpm: None,
            grade: Grade::None,
        };

        assert_eq!(ShownTempo::of(None, Some(&none)), None);
    }

    #[test]
    fn a_zero_file_bpm_counts_as_none() {
        let shown = ShownTempo::of(Some(0.0), Some(&measured(90.0, Grade::Sure)));

        assert_eq!(shown, Some(ShownTempo { bpm: 90.0 }));
    }
}

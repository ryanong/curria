//! The BPM shown for a song.

use crate::song_tempo::grade::{Grade, MeasuredTempo};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownTempo {
    pub bpm: f64,
    /// The user set it.
    pub is_chosen: bool,
}

impl ShownTempo {
    /// The tempo the user set, else the file's BPM, else a measured tempo that
    /// is sure or an estimate, rounded to a whole number.
    pub fn of(
        chosen: Option<u32>,
        file_bpm: Option<f64>,
        measured: Option<&MeasuredTempo>,
    ) -> Option<Self> {
        if let Some(bpm) = chosen {
            return Some(Self {
                bpm: f64::from(bpm),
                is_chosen: true,
            });
        }
        let measured = || {
            let measured = measured.filter(|tempo| tempo.grade != Grade::None)?;
            Some(measured.bpm?.round())
        };
        let bpm = file_bpm.filter(|bpm| *bpm > 0.0).or_else(measured)?;
        Some(Self {
            bpm,
            is_chosen: false,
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

    fn original(bpm: f64) -> ShownTempo {
        ShownTempo {
            bpm,
            is_chosen: false,
        }
    }

    #[test]
    fn a_tempo_the_user_set_wins_over_the_files() {
        let shown = ShownTempo::of(Some(70), Some(140.0), None);

        assert_eq!(
            shown,
            Some(ShownTempo {
                bpm: 70.0,
                is_chosen: true
            })
        );
    }

    #[test]
    fn a_file_bpm_wins_over_a_measured_one() {
        let shown = ShownTempo::of(None, Some(124.0), Some(&measured(62.0, Grade::Sure)));

        assert_eq!(shown, Some(original(124.0)));
    }

    #[test]
    fn without_a_file_bpm_the_measured_tempo_is_shown_with_no_mark() {
        let shown = ShownTempo::of(None, None, Some(&measured(84.3, Grade::Estimate))).unwrap();

        assert_eq!(shown.words(), "84");
    }

    #[test]
    fn a_tempo_graded_none_is_not_shown() {
        let none = MeasuredTempo {
            bpm: None,
            grade: Grade::None,
        };

        assert_eq!(ShownTempo::of(None, None, Some(&none)), None);
    }

    #[test]
    fn a_zero_file_bpm_counts_as_none() {
        let shown = ShownTempo::of(None, Some(0.0), Some(&measured(90.0, Grade::Sure)));

        assert_eq!(shown, Some(original(90.0)));
    }
}

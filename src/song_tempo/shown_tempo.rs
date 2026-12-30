//! What is shown for a song's BPM.

use std::cmp::Ordering;

use crate::song_tempo::grade::{Grade, MeasuredTempo};

/// What a song's BPM can come from, each where there is one.
#[derive(Debug, Clone, Copy, Default)]
pub struct TempoSources {
    /// The user set it.
    pub chosen: Option<u32>,
    /// From the song's file or home.
    pub file_bpm: Option<f64>,
    pub written: Option<WrittenBpm>,
    pub measured: Option<MeasuredTempo>,
}

/// The BPM curria last gave a song in the home.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrittenBpm {
    pub bpm: f64,
    pub is_estimate: bool,
}

/// Stands for Ambient where there is only room for a number. Not a wave, which
/// would look like the mark of an estimate.
const AMBIENT_SYMBOL: &str = "∞";

/// What to show for a song's BPM.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ShownBpm {
    /// Not analyzed yet, or too short to look for a beat.
    #[default]
    Unknown,
    /// Analyzed, with no beat strong enough to count.
    Ambient,
    Tempo(ShownTempo),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShownTempo {
    pub bpm: f64,
    /// The user set it.
    pub is_chosen: bool,
    /// Measured, and not sure.
    pub is_estimate: bool,
}

impl ShownBpm {
    /// The tempo the user set, else the file's BPM, else a measured one rounded
    /// to a whole number. A file's BPM is an estimate while it is still the
    /// estimate curria wrote.
    pub fn of(sources: TempoSources) -> Self {
        if let Some(bpm) = sources.chosen {
            return Self::Tempo(ShownTempo {
                bpm: f64::from(bpm),
                is_chosen: true,
                is_estimate: false,
            });
        }
        if let Some(bpm) = sources.file_bpm.filter(|bpm| *bpm > 0.0) {
            let is_estimate = sources
                .written
                .is_some_and(|written| written.is_estimate && written.bpm == bpm);
            return Self::original(bpm, is_estimate);
        }
        match sources.measured {
            None => Self::Unknown,
            Some(measured) => measured.bpm.map_or(Self::Ambient, |bpm| {
                Self::original(bpm.round(), measured.grade == Grade::Estimate)
            }),
        }
    }

    fn original(bpm: f64, is_estimate: bool) -> Self {
        Self::Tempo(ShownTempo {
            bpm,
            is_chosen: false,
            is_estimate,
        })
    }

    pub fn tempo(self) -> Option<ShownTempo> {
        match self {
            Self::Tempo(tempo) => Some(tempo),
            Self::Unknown | Self::Ambient => None,
        }
    }

    pub fn bpm(self) -> Option<f64> {
        self.tempo().map(|tempo| tempo.bpm)
    }

    pub fn is_chosen(self) -> bool {
        self.tempo().is_some_and(|tempo| tempo.is_chosen)
    }

    /// "124", "~66" for an estimate, "∞" for Ambient, or nothing when unknown.
    pub fn short(self) -> String {
        match self {
            Self::Unknown => String::new(),
            Self::Ambient => AMBIENT_SYMBOL.into(),
            Self::Tempo(tempo) => tempo.words(),
        }
    }

    /// As `short`, with its unit after a number: "~66 BPM".
    pub fn short_with_unit(self) -> String {
        match self {
            Self::Tempo(tempo) => format!("{} BPM", tempo.words()),
            Self::Unknown | Self::Ambient => self.short(),
        }
    }

    /// As `short_with_unit`, but with Ambient spelled out.
    pub fn in_full(self) -> String {
        match self {
            Self::Ambient => "Ambient".into(),
            Self::Unknown | Self::Tempo(_) => self.short_with_unit(),
        }
    }

    /// From slow to fast, after the songs with no number: unknown, then Ambient.
    pub fn compare(self, other: Self) -> Ordering {
        self.place().total_cmp(&other.place())
    }

    fn place(self) -> f64 {
        match self {
            Self::Unknown => -1.0,
            Self::Ambient => 0.0,
            Self::Tempo(tempo) => tempo.bpm,
        }
    }
}

impl ShownTempo {
    fn words(self) -> String {
        let mark = if self.is_estimate { "~" } else { "" };
        format!("{mark}{}", self.bpm.round())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_BEAT: MeasuredTempo = MeasuredTempo {
        bpm: None,
        grade: Grade::None,
    };

    fn measured(bpm: f64, grade: Grade) -> Option<MeasuredTempo> {
        Some(MeasuredTempo {
            bpm: Some(bpm),
            grade,
        })
    }

    #[test]
    fn a_tempo_the_user_set_wins_and_has_no_mark() {
        let shown = ShownBpm::of(TempoSources {
            chosen: Some(68),
            file_bpm: Some(140.0),
            measured: measured(66.0, Grade::Estimate),
            ..Default::default()
        });

        assert_eq!(shown.short(), "68");
        assert!(shown.is_chosen());
    }

    #[test]
    fn a_file_bpm_wins_over_a_measured_one() {
        let shown = ShownBpm::of(TempoSources {
            file_bpm: Some(124.0),
            measured: measured(62.0, Grade::Estimate),
            ..Default::default()
        });

        assert_eq!(shown.short(), "124");
        assert!(!shown.is_chosen());
    }

    #[test]
    fn a_zero_file_bpm_counts_as_none() {
        let shown = ShownBpm::of(TempoSources {
            file_bpm: Some(0.0),
            measured: measured(90.0, Grade::Sure),
            ..Default::default()
        });

        assert_eq!(shown.short(), "90");
    }

    #[test]
    fn a_sure_measured_tempo_is_a_whole_number_with_no_mark() {
        let shown = ShownBpm::of(TempoSources {
            measured: measured(84.3, Grade::Sure),
            ..Default::default()
        });

        assert_eq!(shown.short(), "84");
        assert_eq!(shown.in_full(), "84 BPM");
    }

    #[test]
    fn an_estimate_is_marked() {
        let shown = ShownBpm::of(TempoSources {
            measured: measured(66.25, Grade::Estimate),
            ..Default::default()
        });

        assert_eq!(shown.short(), "~66");
        assert_eq!(shown.in_full(), "~66 BPM");
    }

    #[test]
    fn an_estimate_curria_wrote_stays_marked_only_while_the_file_has_it() {
        let with_file_bpm = |bpm| {
            ShownBpm::of(TempoSources {
                file_bpm: Some(bpm),
                written: Some(WrittenBpm {
                    bpm: 66.0,
                    is_estimate: true,
                }),
                ..Default::default()
            })
        };

        assert_eq!(with_file_bpm(66.0).short(), "~66");
        assert_eq!(with_file_bpm(68.0).short(), "68");
    }

    #[test]
    fn a_sure_bpm_curria_wrote_has_no_mark() {
        let shown = ShownBpm::of(TempoSources {
            file_bpm: Some(84.0),
            written: Some(WrittenBpm {
                bpm: 84.0,
                is_estimate: false,
            }),
            ..Default::default()
        });

        assert_eq!(shown.short(), "84");
    }

    #[test]
    fn a_song_analyzed_with_no_beat_is_ambient() {
        let shown = ShownBpm::of(TempoSources {
            measured: Some(NO_BEAT),
            ..Default::default()
        });

        assert_eq!(shown, ShownBpm::Ambient);
        assert_eq!(shown.short_with_unit(), "∞");
        assert_eq!(shown.in_full(), "Ambient");
        assert_eq!(shown.bpm(), None);
    }

    #[test]
    fn a_song_not_measured_shows_nothing() {
        let shown = ShownBpm::of(TempoSources::default());

        assert_eq!(shown, ShownBpm::Unknown);
        assert_eq!(shown.in_full(), "");
    }

    #[test]
    fn songs_with_no_number_come_before_the_slowest() {
        let slowest = ShownBpm::of(TempoSources {
            chosen: Some(30),
            ..Default::default()
        });
        let mut shown = [slowest, ShownBpm::Ambient, ShownBpm::Unknown];

        shown.sort_by(|a, b| a.compare(*b));

        assert_eq!(shown, [ShownBpm::Unknown, ShownBpm::Ambient, slowest]);
    }
}

use curria::ListedTrack;
use curria::song_tempo::ShownBpm;

use super::FittedTo;

/// A usual pitch range on DJ decks.
const CLOSE_WITHIN: f64 = 0.06;

/// Whole BPMs, both ends included. An end left out is open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BpmRange {
    from: Option<u32>,
    to: Option<u32>,
}

impl BpmRange {
    /// The ends may be the wrong way round.
    pub fn new(from: Option<u32>, to: Option<u32>) -> Self {
        match (from, to) {
            (Some(from), Some(to)) => Self {
                from: Some(from.min(to)),
                to: Some(from.max(to)),
            },
            (from, to) => Self { from, to },
        }
    }

    pub(super) fn close_to(bpm: f64) -> Self {
        let shown = bpm.round();
        let end = |times: f64| Some((shown * times).round() as u32);
        Self {
            from: end(1.0 - CLOSE_WITHIN),
            to: end(1.0 + CLOSE_WITHIN),
        }
    }

    pub fn from(self) -> Option<u32> {
        self.from
    }

    pub fn to(self) -> Option<u32> {
        self.to
    }

    fn holds(self, bpm: f64) -> bool {
        self.from.is_none_or(|from| bpm >= f64::from(from))
            && self.to.is_none_or(|to| bpm <= f64::from(to))
    }

    /// "95–105", "120+" or "to 90".
    pub fn words(self) -> String {
        match (self.from, self.to) {
            (Some(from), Some(to)) => format!("{from}–{to}"),
            (Some(from), None) => format!("{from}+"),
            (None, Some(to)) => format!("to {to}"),
            (None, None) => String::new(),
        }
    }
}

/// One range when they overlap, as between two songs of like tempo.
pub fn close_words(ranges: &[BpmRange]) -> String {
    let from = ranges.iter().filter_map(|range| range.from).max();
    let to = ranges.iter().filter_map(|range| range.to).min();
    if from <= to {
        return BpmRange { from, to }.words();
    }
    let each: Vec<_> = ranges.iter().map(|range| range.words()).collect();
    each.join(", ")
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BpmChoice {
    #[default]
    Any,
    Within(BpmRange),
    /// Close to the songs to fit.
    Close,
    NoSteadyTempo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BpmFilter {
    choice: BpmChoice,
    /// Half or double a song's tempo may be in the range too.
    counts_half_and_double: bool,
}

impl Default for BpmFilter {
    fn default() -> Self {
        Self {
            choice: BpmChoice::Any,
            counts_half_and_double: true,
        }
    }
}

impl BpmFilter {
    pub fn choice(&self) -> BpmChoice {
        self.choice
    }

    pub fn counts_half_and_double(&self) -> bool {
        self.counts_half_and_double
    }

    /// A range open at both ends is any BPM.
    pub fn choose(&mut self, choice: BpmChoice) {
        self.choice = match choice {
            BpmChoice::Within(range) if range == BpmRange::default() => BpmChoice::Any,
            choice => choice,
        };
    }

    pub fn count_half_and_double(&mut self, count: bool) {
        self.counts_half_and_double = count;
    }

    pub fn is_on(&self, fitted: &FittedTo) -> bool {
        match self.choice {
            BpmChoice::Any => false,
            BpmChoice::Within(_) | BpmChoice::NoSteadyTempo => true,
            BpmChoice::Close => fitted.close_tempos().is_some(),
        }
    }

    pub fn keeps(&self, song: &ListedTrack, fitted: &FittedTo) -> bool {
        match self.choice {
            BpmChoice::Any => true,
            BpmChoice::Within(range) => self.is_in(range, song),
            BpmChoice::Close => fitted
                .close_tempos()
                .is_none_or(|ranges| ranges.iter().all(|range| self.is_in(*range, song))),
            BpmChoice::NoSteadyTempo => song.tempo == ShownBpm::Ambient,
        }
    }

    fn is_in(&self, range: BpmRange, song: &ListedTrack) -> bool {
        let Some(shown) = song.tempo.bpm().map(f64::round) else {
            return false;
        };
        let at_other_times =
            self.counts_half_and_double && (range.holds(shown / 2.0) || range.holds(shown * 2.0));
        range.holds(shown) || at_other_times
    }

    pub fn words(&self, fitted: &FittedTo) -> String {
        match self.choice {
            BpmChoice::Any => "Any BPM".into(),
            BpmChoice::Within(range) => range.words(),
            BpmChoice::Close => close_words(&fitted.close_tempos().unwrap_or_default()),
            BpmChoice::NoSteadyTempo => ShownBpm::Ambient.short(),
        }
    }
}

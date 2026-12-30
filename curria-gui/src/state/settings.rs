//! What the Settings screen shows: the preferences in the config file, the
//! sound outputs, and facts about the library, its backups and the models.

use std::path::PathBuf;
use std::time::Duration;

use curria::backups::Backup;
use curria::infra::config::{self, Config, KeyNotation, Volume};
use curria::song_tempo::BpmOffer;

use crate::playback::OutputInUse;
use crate::workers::RequestId;

/// Read on the query worker each time Settings opens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsFacts {
    pub library_path: PathBuf,
    pub library_bytes: u64,
    /// Newest first.
    pub backups: Vec<Backup>,
    pub model_bytes: u64,
    /// Whether measured BPMs can be offered to the home, and for how many.
    pub bpm_offer: BpmOffer,
}

/// An action Settings asks the user to confirm before it runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirming {
    Restore(Backup),
    DeleteLibrary,
    DeleteModels,
    /// Measure every one of the library's songs again.
    AnalyzeAgain {
        songs: usize,
    },
    /// Run both listening models on every one of the library's songs again.
    ListenAgain {
        songs: usize,
    },
}

/// Rough cost of measuring one song again: 1,011 songs took 107 s on a
/// 10-core Mac.
const ANALYSIS_PER_SONG: Duration = Duration::from_millis(110);
/// Rough cost of listening to one song again with both models: about one
/// song a second on the same Mac.
const LISTENING_PER_SONG: Duration = Duration::from_secs(1);

impl Confirming {
    /// Roughly how long the action takes, for those that take a while.
    pub fn estimate(&self) -> Option<Duration> {
        match self {
            Self::AnalyzeAgain { songs } => Some(ANALYSIS_PER_SONG * *songs as u32),
            Self::ListenAgain { songs } => Some(LISTENING_PER_SONG * *songs as u32),
            _ => None,
        }
    }
}

/// One line of the outputs to choose from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputChoice {
    /// `None` is the system default.
    pub output: Option<String>,
    pub is_chosen: bool,
}

impl OutputChoice {
    pub fn words(&self) -> &str {
        output_words(self.output.as_deref())
    }
}

fn output_words(output: Option<&str>) -> &str {
    output.unwrap_or("System default")
}

/// What to measure again for every song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Redo {
    Analysis,
    Listening,
}

#[derive(Debug, Default)]
pub struct Settings {
    pub(super) config_file: Option<PathBuf>,
    pub(super) config: Config,
    /// The volume now, which is saved once the user settles on it.
    pub(super) volume: Volume,
    pub(super) facts: Option<SettingsFacts>,
    pub(super) request: Option<RequestId>,
    pub(super) outputs: Vec<String>,
    pub(super) playing_through: Option<OutputInUse>,
    pub(super) confirming: Option<Confirming>,
}

impl Settings {
    /// The facts, once the latest request for them has come back.
    pub fn facts(&self) -> Option<&SettingsFacts> {
        self.facts.as_ref()
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn chosen_output(&self) -> Option<&str> {
        self.config.sound.output.as_deref()
    }

    pub fn chosen_output_words(&self) -> &str {
        output_words(self.chosen_output())
    }

    pub fn key_notation(&self) -> KeyNotation {
        self.config.keys.notation
    }

    pub fn volume(&self) -> Volume {
        self.volume
    }

    /// The system default, then every output.
    pub fn output_choices(&self) -> Vec<OutputChoice> {
        std::iter::once(None)
            .chain(self.outputs().into_iter().map(Some))
            .map(|output| OutputChoice {
                is_chosen: output.as_deref() == self.chosen_output(),
                output,
            })
            .collect()
    }

    /// The outputs there are, with the chosen one kept even while it is
    /// missing, so the choice can be seen.
    fn outputs(&self) -> Vec<String> {
        let mut outputs = self.outputs.clone();
        if let Some(chosen) = self.chosen_output()
            && !outputs.iter().any(|output| output == chosen)
        {
            outputs.push(chosen.to_string());
        }
        outputs
    }

    /// The output standing in for the chosen one while it is missing.
    pub fn stand_in(&self) -> Option<&str> {
        self.playing_through
            .as_ref()
            .filter(|in_use| in_use.stands_in)
            .map(|in_use| in_use.name.as_str())
    }

    pub fn confirming(&self) -> Option<&Confirming> {
        self.confirming.as_ref()
    }

    pub(super) fn reload_config(&mut self) -> anyhow::Result<()> {
        if let Some(file) = &self.config_file {
            self.config = config::load(file)?;
        }
        Ok(())
    }

    pub(super) fn receive(&mut self, request: RequestId, facts: SettingsFacts) {
        if self.request == Some(request) {
            self.facts = Some(facts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_chosen_output_is_still_listed() {
        let mut settings = Settings {
            outputs: vec!["MacBook Speakers".into()],
            ..Settings::default()
        };
        settings.config.sound.output = Some("Scarlett 2i2".into());

        assert_eq!(settings.outputs(), ["MacBook Speakers", "Scarlett 2i2"]);
    }

    #[test]
    fn facts_from_an_older_request_are_dropped() {
        let mut settings = Settings {
            request: Some(RequestId(2)),
            ..Settings::default()
        };
        let facts = SettingsFacts {
            library_path: "/library.db".into(),
            library_bytes: 1,
            backups: Vec::new(),
            model_bytes: 0,
            bpm_offer: BpmOffer::HomeCannot,
        };

        settings.receive(RequestId(1), facts);

        assert_eq!(settings.facts(), None);
    }
}

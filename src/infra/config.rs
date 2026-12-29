//! Runtime configuration loaded from a TOML file.
//!
//! The file is optional: when it is missing the built-in defaults apply. Its
//! purpose is to make the readiness bar — a usefulness judgement the user
//! makes rather than a derived quantity — tunable without editing code
//! (design Open Question 1).
//!
//! The default location is `~/.curria/config.toml`, next to the library
//! database. A different path can be supplied with the global `--config` flag.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

/// Top-level configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Config {
    /// The `[readiness]` section. Missing entirely in the file means defaults.
    #[serde(default)]
    pub readiness: ReadinessConfig,
    /// The `[sound]` section.
    #[serde(default)]
    pub sound: SoundConfig,
    /// The `[sets]` section.
    #[serde(default)]
    pub sets: SetsConfig,
}

/// The `[sets]` section: what is listed beside a set.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetsConfig {
    /// List the whole library beside a set, not suggestions for its selected
    /// song; absent means suggestions.
    #[serde(default)]
    pub whole_library: bool,
}

/// The `[sound]` section: where songs are played.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SoundConfig {
    /// The name of the output to play through; absent means the system default.
    #[serde(default)]
    pub output: Option<String>,
}

/// The `[readiness]` section: the readiness bar, in human-friendly units.
///
/// Every field is optional; an absent field falls back to the built-in
/// default bar, so a config file can override just one knob.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadinessConfig {
    /// Recall must exceed the label's own prevalence by this many percentage
    /// points (read as a fraction of recall).
    #[serde(default)]
    pub accuracy_margin_pp: Option<f64>,
    /// Minimum precision at the calibrated threshold, in percent.
    #[serde(default)]
    pub min_precision: Option<f64>,
    /// Minimum number of labeled examples.
    #[serde(default)]
    pub min_examples: Option<usize>,
    /// Minimum separability score in `[0, 1]`.
    #[serde(default)]
    pub separability_floor: Option<f64>,
}

/// Load configuration from `path`. A missing file yields the defaults; a file
/// that exists but cannot be parsed is an error rather than a silent fallback.
pub fn load(path: &Path) -> Result<Config> {
    if !path.exists() {
        return Ok(Config::default());
    }

    let text = std::fs::read_to_string(path)
        .with_context(|| format!("Failed to read config file: {}", path.display()))?;
    let config: Config = toml::from_str(&text)
        .with_context(|| format!("Failed to parse config file: {}", path.display()))?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_toml_section() {
        let text = "\
            [readiness]\n\
            accuracy_margin_pp = 30\n\
            min_precision = 60\n\
            min_examples = 40\n\
            separability_floor = 0.55\n";
        let config: Config = toml::from_str(text).unwrap();
        assert_eq!(config.readiness.accuracy_margin_pp, Some(30.0));
        assert_eq!(config.readiness.min_precision, Some(60.0));
        assert_eq!(config.readiness.min_examples, Some(40));
        assert_eq!(config.readiness.separability_floor, Some(0.55));
    }

    #[test]
    fn partial_section_leaves_absent_fields_unset() {
        let config: Config = toml::from_str("[readiness]\nmin_examples = 120\n").unwrap();
        assert_eq!(config.readiness.min_examples, Some(120));
        assert_eq!(config.readiness.accuracy_margin_pp, None);
    }

    #[test]
    fn parses_the_chosen_sound_output() {
        let config: Config = toml::from_str("[sound]\noutput = \"Scarlett 2i2\"\n").unwrap();
        assert_eq!(config.sound.output.as_deref(), Some("Scarlett 2i2"));
    }

    #[test]
    fn no_sound_section_means_the_system_default() {
        let config: Config = toml::from_str("").unwrap();
        assert_eq!(config.sound.output, None);
    }

    #[test]
    fn parses_whole_library_beside_a_set() {
        let config: Config = toml::from_str("[sets]\nwhole_library = true\n").unwrap();
        assert!(config.sets.whole_library);
    }

    #[test]
    fn whole_library_is_off_when_absent() {
        let config: Config = toml::from_str("").unwrap();
        assert!(!config.sets.whole_library);
    }
}

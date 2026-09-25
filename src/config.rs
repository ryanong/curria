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
use std::path::{Path, PathBuf};

use crate::readiness::ReadinessBar;

/// Top-level configuration.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Config {
    /// The `[readiness]` section. Missing entirely in the file means defaults.
    #[serde(default)]
    pub readiness: ReadinessConfig,
}

/// The `[readiness]` section: the readiness bar, in human-friendly units.
///
/// Every field is optional; an absent field falls back to
/// [`ReadinessBar::default`], so a config file can override just one knob.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadinessConfig {
    /// Recall must exceed the label's own prevalence by this many percentage
    /// points (maps to [`ReadinessBar::accuracy_margin`] as a fraction).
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

impl ReadinessConfig {
    /// Build the effective bar, layering configured values over the defaults.
    pub fn bar(&self) -> ReadinessBar {
        let d = ReadinessBar::default();
        ReadinessBar {
            accuracy_margin: self
                .accuracy_margin_pp
                .map(|pp| pp / 100.0)
                .unwrap_or(d.accuracy_margin),
            min_precision: self
                .min_precision
                .map(|p| p / 100.0)
                .unwrap_or(d.min_precision),
            min_examples: self.min_examples.unwrap_or(d.min_examples),
            separability_floor: self.separability_floor.unwrap_or(d.separability_floor),
        }
    }
}

/// Path to the default config file (`~/.curria/config.toml`), derived from the
/// default database location so the two stay adjacent.
pub fn default_config_path() -> Result<PathBuf> {
    let db = crate::store::default_db_path()?;
    let dir = db
        .parent()
        .context("database path has no parent directory")?
        .to_path_buf();
    Ok(dir.join("config.toml"))
}

/// Load configuration from `path`, or the default location when `path` is
/// `None`. A missing file yields the defaults; a file that exists but cannot
/// be parsed is an error rather than a silent fallback.
pub fn load(path: Option<&Path>) -> Result<Config> {
    let path = match path {
        Some(p) => p.to_path_buf(),
        None => default_config_path()?,
    };

    if !path.exists() {
        return Ok(Config::default());
    }

    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("Failed to read config file: {}", path.display()))?;
    let config: Config = toml::from_str(&text)
        .with_context(|| format!("Failed to parse config file: {}", path.display()))?;
    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_config_uses_defaults() {
        let c = ReadinessConfig::default();
        let d = ReadinessBar::default();
        let bar = c.bar();
        assert_eq!(bar.accuracy_margin, d.accuracy_margin);
        assert_eq!(bar.min_precision, d.min_precision);
        assert_eq!(bar.min_examples, d.min_examples);
        assert_eq!(bar.separability_floor, d.separability_floor);
    }

    #[test]
    fn percent_fields_are_scaled_to_fractions() {
        let c = ReadinessConfig {
            accuracy_margin_pp: Some(10.0),
            min_precision: Some(75.0),
            min_examples: Some(3),
            separability_floor: Some(0.4),
        };
        let bar = c.bar();
        assert!((bar.accuracy_margin - 0.10).abs() < 1e-9);
        assert!((bar.min_precision - 0.75).abs() < 1e-9);
        assert_eq!(bar.min_examples, 3);
        assert_eq!(bar.separability_floor, 0.4);
    }

    #[test]
    fn parses_toml_section() {
        let text = "\
            [readiness]\n\
            accuracy_margin_pp = 30\n\
            min_precision = 60\n\
            min_examples = 40\n\
            separability_floor = 0.55\n";
        let config: Config = toml::from_str(text).unwrap();
        let bar = config.readiness.bar();
        assert!((bar.accuracy_margin - 0.30).abs() < 1e-9);
        assert!((bar.min_precision - 0.60).abs() < 1e-9);
        assert_eq!(bar.min_examples, 40);
        assert_eq!(bar.separability_floor, 0.55);
    }

    #[test]
    fn partial_section_keeps_defaults_for_absent_fields() {
        let text = "[readiness]\nmin_examples = 120\n";
        let config: Config = toml::from_str(text).unwrap();
        let bar = config.readiness.bar();
        assert_eq!(bar.min_examples, 120);
        assert_eq!(bar.accuracy_margin, ReadinessBar::default().accuracy_margin);
    }
}

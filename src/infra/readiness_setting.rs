//! The four values of the readiness bar the user can change, with the range
//! each one allows, in the config file's units.

use anyhow::{Result, bail};
use std::path::Path;

use crate::infra::config::ReadinessConfig;
use crate::infra::config_file::ConfigFile;

const SECTION: &str = "readiness";

/// One value of the readiness bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadinessSetting {
    AccuracyMargin,
    MinPrecision,
    MinExamples,
    SeparabilityFloor,
}

impl ReadinessSetting {
    pub const ALL: [Self; 4] = [
        Self::AccuracyMargin,
        Self::MinPrecision,
        Self::MinExamples,
        Self::SeparabilityFloor,
    ];

    /// The key in the `[readiness]` section.
    pub fn key(self) -> &'static str {
        match self {
            Self::AccuracyMargin => "accuracy_margin_pp",
            Self::MinPrecision => "min_precision",
            Self::MinExamples => "min_examples",
            Self::SeparabilityFloor => "separability_floor",
        }
    }

    /// The value the config gives, if it sets one.
    pub fn configured(self, config: &ReadinessConfig) -> Option<f64> {
        match self {
            Self::AccuracyMargin => config.accuracy_margin_pp,
            Self::MinPrecision => config.min_precision,
            Self::MinExamples => config.min_examples.map(|count| count as f64),
            Self::SeparabilityFloor => config.separability_floor,
        }
    }

    /// Save `value`, refusing one outside the setting's range.
    pub fn save(self, config_path: &Path, value: f64) -> Result<()> {
        self.check(value)?;
        let file = ConfigFile::at(config_path);
        match self {
            Self::MinExamples => file.set(SECTION, self.key(), value as i64),
            _ => file.set(SECTION, self.key(), value),
        }
    }

    /// Remove the value, so the default applies again.
    pub fn reset(self, config_path: &Path) -> Result<()> {
        ConfigFile::at(config_path).remove(SECTION, self.key())
    }

    fn check(self, value: f64) -> Result<()> {
        match self {
            Self::AccuracyMargin | Self::MinPrecision if !(0.0..=100.0).contains(&value) => {
                bail!("must be between 0 and 100")
            }
            Self::SeparabilityFloor if !(0.0..=1.0).contains(&value) => {
                bail!("must be between 0 and 1")
            }
            Self::MinExamples if value < 1.0 || value.fract() != 0.0 => {
                bail!("must be a whole number of at least 1")
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infra::config;
    use std::path::PathBuf;

    fn scratch_path() -> PathBuf {
        std::env::temp_dir()
            .join(format!("curria-readiness-{}", uuid::Uuid::new_v4()))
            .join("config.toml")
    }

    #[test]
    fn saved_minimum_examples_is_read_back() {
        let path = scratch_path();

        ReadinessSetting::MinExamples.save(&path, 60.0).unwrap();

        assert_eq!(
            config::load(&path).unwrap().readiness.min_examples,
            Some(60)
        );
    }

    #[test]
    fn reset_removes_the_value() {
        let path = scratch_path();
        ReadinessSetting::MinPrecision.save(&path, 70.0).unwrap();

        ReadinessSetting::MinPrecision.reset(&path).unwrap();

        assert_eq!(config::load(&path).unwrap().readiness.min_precision, None);
    }

    #[test]
    fn refuses_separability_above_one() {
        let path = scratch_path();

        let error = ReadinessSetting::SeparabilityFloor
            .save(&path, 1.5)
            .unwrap_err();

        assert_eq!(error.to_string(), "must be between 0 and 1");
        assert!(!path.exists());
    }

    #[test]
    fn refuses_percentages_outside_zero_to_one_hundred() {
        let path = scratch_path();

        assert!(ReadinessSetting::AccuracyMargin.save(&path, -1.0).is_err());
        assert!(ReadinessSetting::MinPrecision.save(&path, 101.0).is_err());
    }

    #[test]
    fn refuses_minimum_examples_that_are_not_whole_and_positive() {
        let path = scratch_path();

        assert!(ReadinessSetting::MinExamples.save(&path, 0.0).is_err());
        assert!(ReadinessSetting::MinExamples.save(&path, 2.5).is_err());
    }

    #[test]
    fn accepts_the_bounds() {
        let path = scratch_path();

        ReadinessSetting::MinPrecision.save(&path, 100.0).unwrap();
        ReadinessSetting::SeparabilityFloor
            .save(&path, 0.0)
            .unwrap();
        ReadinessSetting::MinExamples.save(&path, 1.0).unwrap();
    }
}

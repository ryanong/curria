//! Changing one value in the config file while keeping everything else in it,
//! comments included.

use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use toml_edit::{DocumentMut, Item, Table, Value};

/// The config file on disk, edited one key at a time.
pub struct ConfigFile {
    path: PathBuf,
}

impl ConfigFile {
    pub fn at(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
        }
    }

    /// Set `section.key` to `value`, creating the file or section if needed.
    pub fn set(&self, section: &str, key: &str, value: impl Into<Value>) -> Result<()> {
        let mut document = self.read()?;
        let table = document
            .entry(section)
            .or_insert_with(|| Item::Table(Table::new()))
            .as_table_mut()
            .with_context(|| format!("[{section}] in the config file is not a table"))?;
        table[key] = Item::Value(value.into());
        self.write(&document)
    }

    /// Remove `section.key`, so its default applies again.
    pub fn remove(&self, section: &str, key: &str) -> Result<()> {
        let mut document = self.read()?;
        if let Some(table) = document.get_mut(section).and_then(Item::as_table_mut) {
            table.remove(key);
        }
        self.write(&document)
    }

    fn read(&self) -> Result<DocumentMut> {
        if !self.path.exists() {
            return Ok(DocumentMut::new());
        }
        let text = std::fs::read_to_string(&self.path)
            .with_context(|| format!("Failed to read config file: {}", self.path.display()))?;
        text.parse()
            .with_context(|| format!("Failed to parse config file: {}", self.path.display()))
    }

    fn write(&self, document: &DocumentMut) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.path, document.to_string())
            .with_context(|| format!("Failed to write config file: {}", self.path.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch_path() -> PathBuf {
        std::env::temp_dir()
            .join(format!("curria-config-{}", uuid::Uuid::new_v4()))
            .join("config.toml")
    }

    #[test]
    fn setting_a_value_keeps_comments_and_other_values() {
        let path = scratch_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "# my bar\n[readiness]\nmin_examples = 40\n").unwrap();

        ConfigFile::at(&path)
            .set("sound", "output", "Scarlett 2i2")
            .unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("# my bar"));
        assert!(text.contains("min_examples = 40"));
        assert!(text.contains("output = \"Scarlett 2i2\""));
    }

    #[test]
    fn setting_a_value_creates_a_missing_file() {
        let path = scratch_path();

        ConfigFile::at(&path)
            .set("readiness", "min_examples", 60)
            .unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("[readiness]\nmin_examples = 60"));
    }

    #[test]
    fn removing_a_value_leaves_the_rest() {
        let path = scratch_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(
            &path,
            "[readiness]\nmin_examples = 40\nmin_precision = 60\n",
        )
        .unwrap();

        ConfigFile::at(&path)
            .remove("readiness", "min_precision")
            .unwrap();

        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "[readiness]\nmin_examples = 40\n");
    }
}

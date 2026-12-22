use anyhow::{Context, Result};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::Backup;

/// Backups kept; older ones are deleted when a new one is made.
const BACKUPS_KEPT: usize = 10;

/// The folder backups of the library are kept in.
#[derive(Debug, Clone)]
pub struct LibraryBackups {
    dir: PathBuf,
}

impl LibraryBackups {
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            dir: dir.to_path_buf(),
        }
    }

    /// Copy the database `conn` holds, with every change made so far, into a
    /// new backup, then delete the oldest beyond the ones kept.
    pub fn back_up(&self, conn: &Connection) -> Result<Backup> {
        std::fs::create_dir_all(&self.dir).with_context(|| {
            format!("Failed to create backup folder {}", self.dir.display())
        })?;
        let path = self.unused_path();
        conn.execute("VACUUM INTO ?1", [path.to_string_lossy()])
            .with_context(|| format!("Failed to back up the library to {}", path.display()))?;
        self.prune()?;
        Backup::read(&path).context("The backup just made cannot be read")
    }

    /// Every backup, newest first.
    pub fn list(&self) -> Result<Vec<Backup>> {
        if !self.dir.exists() {
            return Ok(Vec::new());
        }
        let mut backups: Vec<Backup> = std::fs::read_dir(&self.dir)?
            .filter_map(|entry| Backup::read(&entry.ok()?.path()))
            .collect();
        backups.sort_by(|a, b| b.path.cmp(&a.path));
        Ok(backups)
    }

    fn unused_path(&self) -> PathBuf {
        let mut millis = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        loop {
            let path = self.dir.join(Backup::file_name(millis));
            if !path.exists() {
                return path;
            }
            millis += 1;
        }
    }

    fn prune(&self) -> Result<()> {
        for old in self.list()?.iter().skip(BACKUPS_KEPT) {
            std::fs::remove_file(&old.path)
                .with_context(|| format!("Failed to delete old backup {}", old.path.display()))?;
        }
        Ok(())
    }
}

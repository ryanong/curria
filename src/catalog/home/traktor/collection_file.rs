//! The `collection.nml` file itself: replacing it whole, backing it up and
//! judging whether Curria may write it.

use anyhow::{Context, Result};
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::catalog::home::WriteReadiness;
use crate::catalog::home::traktor::nml::root_attribute;

/// Backups kept per Traktor collection; older ones are deleted.
const BACKUPS_KEPT: usize = 10;

const BACKUP_PREFIX: &str = "collection-";

/// `NML VERSION`s whose files Curria has written and Traktor has reopened.
const TESTED_NML_VERSIONS: &[&str] = &["19", "20"];

/// Replace `path` with `bytes` through a sibling temp file, so an
/// interrupted write leaves the old file or the new one, never a mix.
pub fn replace_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    let temp = temp_path(path);
    let written = write_synced(&temp, bytes);
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written.with_context(|| format!("Failed to write {}", temp.display()))?;
    std::fs::rename(&temp, path).with_context(|| format!("Failed to replace {}", path.display()))
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".curria-tmp");
    path.with_file_name(name)
}

fn write_synced(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Copy `collection` into `backup_dir` under a timestamped name, keeping only
/// the newest [`BACKUPS_KEPT`].
pub fn back_up(collection: &Path, backup_dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(backup_dir)
        .with_context(|| format!("Failed to create backup directory {}", backup_dir.display()))?;
    let millis = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_millis();
    let backup = backup_dir.join(format!("{BACKUP_PREFIX}{millis:015}.nml"));
    std::fs::copy(collection, &backup).with_context(|| {
        format!(
            "Failed to back up Traktor collection to {}",
            backup.display()
        )
    })?;
    prune_backups(backup_dir)?;
    Ok(backup)
}

fn prune_backups(backup_dir: &Path) -> Result<()> {
    let mut backups: Vec<PathBuf> = std::fs::read_dir(backup_dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| {
            path.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(BACKUP_PREFIX))
        })
        .collect();
    backups.sort();
    let excess = backups.len().saturating_sub(BACKUPS_KEPT);
    for old in &backups[..excess] {
        std::fs::remove_file(old)?;
    }
    Ok(())
}

/// Whether Curria may write `collection` right now.
pub fn write_readiness(collection: &Path) -> WriteReadiness {
    match traktor_is_running() {
        Ok(false) => {}
        Ok(true) => return WriteReadiness::Blocked("Close Traktor".to_string()),
        Err(e) => {
            return WriteReadiness::Blocked(format!("Cannot tell whether Traktor is running: {e}"));
        }
    }
    match nml_version(collection) {
        Ok(version) => version_readiness(version.as_deref()),
        Err(e) => WriteReadiness::Blocked(format!("Cannot read {}: {e:#}", collection.display())),
    }
}

fn nml_version(collection: &Path) -> Result<Option<String>> {
    let file = std::fs::File::open(collection)?;
    root_attribute(std::io::BufReader::new(file), "VERSION")
}

fn version_readiness(version: Option<&str>) -> WriteReadiness {
    match version {
        Some(v) if TESTED_NML_VERSIONS.contains(&v) => WriteReadiness::Ready,
        other => WriteReadiness::Unsupported(format!(
            "Curria has not been tested with Traktor collection version {}",
            other.unwrap_or("(none)")
        )),
    }
}

/// Traktor rewrites its collection when it quits, undoing any change made
/// while it ran. Its process is `Traktor` on macOS, `Traktor.exe` on Windows.
fn traktor_is_running() -> Result<bool, sysinfo::Error> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
    let mut system = System::new()?;
    system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    Ok(system
        .processes()
        .values()
        .any(|p| p.name().to_string_lossy().starts_with("Traktor")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tested_version_is_writable() {
        assert_eq!(version_readiness(Some("19")), WriteReadiness::Ready);
    }

    #[test]
    fn an_untested_version_is_unsupported() {
        assert!(matches!(
            version_readiness(Some("27")),
            WriteReadiness::Unsupported(_)
        ));
    }

    #[test]
    fn a_collection_without_a_version_is_unsupported() {
        assert!(matches!(
            version_readiness(None),
            WriteReadiness::Unsupported(_)
        ));
    }
}

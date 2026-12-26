use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PREFIX: &str = "library-";
const EXTENSION: &str = ".db";

/// One backup of the library, named by the moment it was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    pub made_at: SystemTime,
    pub size_bytes: u64,
}

impl Backup {
    /// The file name for a backup made `millis` after the epoch. Zero-padded,
    /// so sorting names sorts by time.
    pub(super) fn file_name(millis: u128) -> String {
        format!("{PREFIX}{millis:015}{EXTENSION}")
    }

    /// The backup at `path`, or `None` when the file is not a backup.
    pub(super) fn read(path: &Path) -> Option<Self> {
        let name = path.file_name()?.to_str()?;
        let millis: u64 = name
            .strip_prefix(PREFIX)?
            .strip_suffix(EXTENSION)?
            .parse()
            .ok()?;
        Some(Self {
            path: path.to_path_buf(),
            made_at: UNIX_EPOCH + Duration::from_millis(millis),
            size_bytes: std::fs::metadata(path).ok()?.len(),
        })
    }
}

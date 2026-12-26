use anyhow::{Context, Result, bail, ensure};
use rusqlite::Connection;
use rusqlite::backup::{Backup as Copy, StepResult};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::{Backup, LibraryBackups};
use crate::infra::db::Db;

/// Copied in one step, so no other connection sees half a library.
const ALL_PAGES: std::ffi::c_int = -1;

const RETRY_EVERY: Duration = Duration::from_millis(50);

/// How long to wait for another connection's write to finish.
const WAIT_FOR_WRITERS: Duration = Duration::from_secs(30);

/// The library's database, which a backup can be copied into, or an empty
/// library, while the app keeps it open: every connection to it sees the
/// copy from its next query.
pub struct LibraryFiles {
    db: PathBuf,
    backups: LibraryBackups,
}

impl LibraryFiles {
    pub fn new(db: &Path, backups: LibraryBackups) -> Self {
        Self {
            db: db.to_path_buf(),
            backups,
        }
    }

    /// The library at `db`, with its backups in `backups/library` beside it:
    /// `~/.curria/backups/library` for the usual library.
    pub fn beside(db: &Path) -> Self {
        let folder = db.parent().unwrap_or(Path::new("."));
        Self::new(
            db,
            LibraryBackups::in_dir(&folder.join("backups").join("library")),
        )
    }

    pub fn backups(&self) -> &LibraryBackups {
        &self.backups
    }

    pub fn path(&self) -> &Path {
        &self.db
    }

    /// Disk the library uses, counting changes not yet folded into the file.
    pub fn size_bytes(&self) -> u64 {
        std::iter::once(self.db.clone())
            .chain(companions(&self.db))
            .filter_map(|file| std::fs::metadata(file).ok())
            .map(|metadata| metadata.len())
            .sum()
    }

    /// Back up the current library, then copy `backup` into it. A backup from
    /// an older Curria is brought up to date; one from a newer Curria is
    /// refused. A failure before the copy leaves the library as it was.
    pub fn restore(&self, backup: &Backup) -> Result<Backup> {
        ensure!(
            backup.path.exists(),
            "The backup {} is gone",
            backup.path.display()
        );
        let safety = self.back_up_current()?;
        let incoming = self.with_suffix(".restoring");
        let copied = std::fs::copy(&backup.path, &incoming)
            .with_context(|| format!("Failed to copy the backup {}", backup.path.display()))
            .and_then(|_| self.copy_into_library(&incoming));
        remove_with_companions(&incoming);
        copied?;
        Ok(safety)
    }

    /// Back up the current library, then empty it.
    pub fn delete(&self) -> Result<Backup> {
        let safety = self.back_up_current()?;
        let empty = self.with_suffix(".empty");
        remove_with_companions(&empty);
        let emptied = self.copy_into_library(&empty);
        remove_with_companions(&empty);
        emptied?;
        Ok(safety)
    }

    fn back_up_current(&self) -> Result<Backup> {
        self.backups.back_up(&self.connect()?)
    }

    /// Open `source` once, which brings its schema up to date or refuses it,
    /// then copy it over the library.
    fn copy_into_library(&self, source: &Path) -> Result<()> {
        drop(Db::open(source)?);
        let source = Connection::open(source)?;
        let mut library = self.connect()?;
        let copy = Copy::new(&source, &mut library)?;
        let waiting_since = Instant::now();
        loop {
            match copy
                .step(ALL_PAGES)
                .context("Failed to copy into the library")?
            {
                StepResult::Done => return Ok(()),
                _ if waiting_since.elapsed() > WAIT_FOR_WRITERS => {
                    bail!("The library stayed busy, so nothing was copied into it")
                }
                _ => std::thread::sleep(RETRY_EVERY),
            }
        }
    }

    fn connect(&self) -> Result<Connection> {
        let conn = Connection::open(&self.db)
            .with_context(|| format!("Failed to open the library at {}", self.db.display()))?;
        conn.busy_timeout(WAIT_FOR_WRITERS)?;
        Ok(conn)
    }

    fn with_suffix(&self, suffix: &str) -> PathBuf {
        let mut name = self.db.clone().into_os_string();
        name.push(suffix);
        PathBuf::from(name)
    }
}

/// The write-ahead log and shared-memory files SQLite keeps beside `db`.
fn companions(db: &Path) -> [PathBuf; 2] {
    ["-wal", "-shm"].map(|suffix| {
        let mut name = db.to_path_buf().into_os_string();
        name.push(suffix);
        PathBuf::from(name)
    })
}

fn remove_companions(db: &Path) -> Result<()> {
    for file in companions(db) {
        if file.exists() {
            std::fs::remove_file(&file)
                .with_context(|| format!("Failed to remove {}", file.display()))?;
        }
    }
    Ok(())
}

fn remove_with_companions(db: &Path) {
    let _ = std::fs::remove_file(db);
    let _ = remove_companions(db);
}

//! The SQLite connection every context's repository reads and writes through.

use anyhow::{Context, Result};
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::path::Path;
use std::time::Duration;

use crate::infra::migrations;

/// How long a write waits for another connection's write lock before failing,
/// so two libraries open on one database (as the GUI's workers are) queue
/// their writes instead of erroring. rusqlite's default matches today, but
/// its docs say that default may change.
const WRITE_LOCK_WAIT: Duration = Duration::from_secs(5);

/// An open, migrated library database.
///
/// Holds a single connection. Repositories borrow it for reads, and a write
/// that spans contexts opens one [`Transaction`] and hands it to each
/// repository, so the whole unit commits or none of it does.
pub struct Db {
    conn: Connection,
    migration_notices: Vec<String>,
}

impl Db {
    /// Open (or create) the database at `path` and bring its schema up to
    /// date. `":memory:"` opens a private in-memory database.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create database directory: {}", parent.display())
            })?;
        }

        let conn = Connection::open(path)
            .with_context(|| format!("Failed to open database: {}", path.display()))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        conn.busy_timeout(WRITE_LOCK_WAIT)?;

        let migration_notices = migrations::run(&conn)?;
        Ok(Self {
            conn,
            migration_notices,
        })
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Begin a transaction. Dropping it without committing rolls it back.
    pub fn transaction(&self) -> Result<Transaction<'_>> {
        Ok(self.conn.unchecked_transaction()?)
    }

    /// Begin a transaction that holds the write lock from the start, for work
    /// that reads before it writes. SQLite refuses, rather than waits for, one
    /// that reads first and then finds another connection writing.
    pub fn write_transaction(&self) -> Result<Transaction<'_>> {
        Ok(Transaction::new_unchecked(
            &self.conn,
            TransactionBehavior::Immediate,
        )?)
    }

    /// Messages a migration produced while opening, for the caller to show.
    pub fn migration_notices(&self) -> &[String] {
        &self.migration_notices
    }
}

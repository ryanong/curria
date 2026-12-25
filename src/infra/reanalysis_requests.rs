//! Requests to measure every song again. A song whose results are older than
//! its kind's request is planned again; once redone, its newer row drops it
//! out, so a stopped update resumes. The request is never cleared.

use anyhow::Result;
use rusqlite::{Connection, params};

/// SQL for when every song was last asked to be analyzed again; NULL when
/// never, which compares as false.
pub(crate) const ANALYSIS_REQUESTED: &str =
    "(SELECT requested_at FROM reanalysis_requests WHERE kind = 'analysis')";

/// SQL for when every song was last asked to be listened to again.
pub(crate) const LISTENING_REQUESTED: &str =
    "(SELECT requested_at FROM reanalysis_requests WHERE kind = 'listening')";

/// Record a request of `kind` ('analysis' or 'listening') now.
pub(crate) fn request(conn: &Connection, kind: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO reanalysis_requests (kind, requested_at) VALUES (?1, datetime('now'))
         ON CONFLICT(kind) DO UPDATE SET requested_at = excluded.requested_at",
        params![kind],
    )?;
    Ok(())
}

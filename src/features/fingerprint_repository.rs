//! Persistence for `fingerprints`: one per song, under the analysis version
//! that took it.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::TrackId;
use crate::features::fingerprint::Fingerprint;

pub struct FingerprintRepository<'a> {
    conn: &'a Connection,
}

impl<'a> FingerprintRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    pub fn write(&self, track_id: TrackId, fingerprint: &Fingerprint, version: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO fingerprints (track_id, fingerprint, analyzer_version) VALUES (?1, ?2, ?3)
             ON CONFLICT(track_id) DO UPDATE SET
                fingerprint = excluded.fingerprint, analyzer_version = excluded.analyzer_version",
            params![track_id, fingerprint.to_blob(), version],
        )?;
        Ok(())
    }

    pub fn get(&self, track_id: TrackId) -> Result<Option<Fingerprint>> {
        let blob: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT fingerprint FROM fingerprints WHERE track_id = ?1",
                params![track_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(blob.map(|blob| Fingerprint::from_blob(&blob)))
    }
}

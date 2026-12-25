//! Persistence for `muq_track_embeddings`: one MuQ vector per track, under its
//! own version.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::repository::{AUDIO_SOURCE_COLUMNS, PRESENT_IN_HOME, row_to_audio_source};
use crate::infra::reanalysis_requests::LISTENING_REQUESTED;
use crate::catalog::{AudioSource, TrackId};
use crate::embedding::repository::{blob_to_embedding, embedding_to_blob};

/// One track's MuQ vector and how many windows it averages.
#[derive(Debug, Clone, PartialEq)]
pub struct MuqEmbedding {
    /// Unit length.
    pub vector: Vec<f32>,
    pub window_count: usize,
}

/// Reads and writes MuQ embeddings over a borrowed connection.
pub struct MuqRepository<'a> {
    conn: &'a Connection,
}

impl<'a> MuqRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Store one track's embedding, replacing any existing one.
    pub fn write(&self, track_id: TrackId, embedding: &MuqEmbedding, version: i64) -> Result<()> {
        self.conn.execute(
            "INSERT INTO muq_track_embeddings (track_id, embedding, window_count, muq_version)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(track_id) DO UPDATE SET
                embedding    = excluded.embedding,
                window_count = excluded.window_count,
                muq_version  = excluded.muq_version,
                created_at   = datetime('now')",
            params![
                track_id,
                embedding_to_blob(&embedding.vector),
                embedding.window_count as i64,
                version,
            ],
        )?;
        Ok(())
    }

    /// One track's embedding at `version`. `None` when it has none, or only
    /// one from another version: the two are not comparable.
    pub fn get(&self, track_id: TrackId, version: i64) -> Result<Option<MuqEmbedding>> {
        Ok(self
            .conn
            .query_row(
                "SELECT embedding, window_count FROM muq_track_embeddings
                 WHERE track_id = ?1 AND muq_version = ?2",
                params![track_id, version],
                |row| {
                    let blob: Vec<u8> = row.get(0)?;
                    let window_count: i64 = row.get(1)?;
                    Ok(MuqEmbedding {
                        vector: blob_to_embedding(&blob),
                        window_count: window_count as usize,
                    })
                },
            )
            .optional()?)
    }

    /// Tracks with no embedding, one older than `version`, or one made before
    /// the user asked to listen to every song again.
    pub fn tracks_needing_embeddings(&self, version: i64) -> Result<Vec<AudioSource>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {AUDIO_SOURCE_COLUMNS}
             FROM tracks t
             LEFT JOIN muq_track_embeddings m ON t.id = m.track_id
             WHERE {PRESENT_IN_HOME} AND (m.track_id IS NULL OR m.muq_version < ?1
                                          OR m.created_at < {LISTENING_REQUESTED})"
        ))?;
        let rows = stmt.query_map(params![version], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

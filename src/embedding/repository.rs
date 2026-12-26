//! Persistence for the embedding context's tables: `embeddings` (one row per
//! chunk) and `track_embeddings` (the derived track-level summary).

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::AudioSource;
use crate::catalog::TrackId;
use crate::catalog::repository::{AUDIO_SOURCE_COLUMNS, PRESENT_IN_HOME, row_to_audio_source};
use crate::infra::reanalysis_requests::LISTENING_REQUESTED;
use crate::embedding::vectors::{homogeneity, mean_embedding};

/// One chunk embedding belonging to a track.
#[derive(Debug, Clone)]
pub struct ChunkEmbedding {
    pub chunk_index: usize,
    pub offset_secs: f64,
    pub embedding: Vec<f32>,
}

/// A chunk embedding together with the track it belongs to.
#[derive(Debug, Clone)]
pub struct TrackChunkEmbedding {
    pub track_id: TrackId,
    pub chunk_index: usize,
    pub offset_secs: f64,
    pub embedding: Vec<f32>,
}

/// Derived track-level embedding summary.
#[derive(Debug, Clone)]
pub struct TrackEmbeddingInfo {
    pub homogeneity: Option<f32>,
    pub chunk_count: usize,
    pub analyzer_version: i64,
}

/// Everything stored for one track: its chunk rows and the track-level
/// summary derived from them.
#[derive(Debug, Clone)]
pub struct TrackEmbedding {
    pub chunks: Vec<ChunkEmbedding>,
    /// L2-normalized mean of the chunk vectors.
    pub mean: Vec<f32>,
    /// Mean pairwise chunk similarity; `None` for fewer than two chunks.
    pub homogeneity: Option<f32>,
}

impl TrackEmbedding {
    /// Derive the track-level summary from a track's chunks.
    pub fn from_chunks(chunks: Vec<ChunkEmbedding>) -> Self {
        let vectors: Vec<Vec<f32>> = chunks.iter().map(|c| c.embedding.clone()).collect();
        Self {
            mean: mean_embedding(&vectors),
            homogeneity: homogeneity(&vectors),
            chunks,
        }
    }
}

/// Reads and writes embeddings over a borrowed connection.
pub struct EmbeddingRepository<'a> {
    conn: &'a Connection,
}

impl<'a> EmbeddingRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Replace one track's embedding state: its chunk rows and track-level
    /// row, recorded under `analyzer_version`.
    ///
    /// Several statements; run it inside a transaction so an interruption can
    /// never leave chunk rows without their track-level row (or vice versa).
    /// The skip-existing logic keys on the track-level row, so a partial write
    /// would be mistaken for a complete one. Existing chunk rows are deleted
    /// first, so a re-run never leaves duplicates or stale rows behind.
    pub fn write(
        &self,
        track_id: TrackId,
        embedding: &TrackEmbedding,
        analyzer_version: i64,
    ) -> Result<()> {
        self.conn.execute(
            "DELETE FROM embeddings WHERE track_id = ?1",
            params![track_id],
        )?;
        {
            let mut stmt = self.conn.prepare(
                "INSERT INTO embeddings (track_id, chunk_index, offset_secs, embedding, analyzer_version)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for chunk in &embedding.chunks {
                stmt.execute(params![
                    track_id,
                    chunk.chunk_index as i64,
                    chunk.offset_secs,
                    embedding_to_blob(&chunk.embedding),
                    analyzer_version,
                ])?;
            }
        }

        self.conn.execute(
            "INSERT INTO track_embeddings (track_id, mean_embedding, homogeneity, chunk_count, analyzer_version)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(track_id) DO UPDATE SET
                mean_embedding   = excluded.mean_embedding,
                homogeneity      = excluded.homogeneity,
                chunk_count      = excluded.chunk_count,
                analyzer_version = excluded.analyzer_version,
                created_at       = datetime('now')",
            params![
                track_id,
                embedding_to_blob(&embedding.mean),
                embedding.homogeneity,
                embedding.chunks.len() as i64,
                analyzer_version,
            ],
        )?;
        Ok(())
    }

    /// Tracks needing embedding work: no track-level row at all, one computed
    /// under an older analyzer version, or one made before the user asked to
    /// listen to every song again.
    pub fn tracks_needing_embeddings(&self, analyzer_version: i64) -> Result<Vec<AudioSource>> {
        self.query_sources(
            &format!(
                "SELECT {AUDIO_SOURCE_COLUMNS}
                 FROM tracks t
                 LEFT JOIN track_embeddings e ON t.id = e.track_id
                 WHERE {PRESENT_IN_HOME} AND (e.track_id IS NULL OR e.analyzer_version < ?1
                                              OR e.created_at < {LISTENING_REQUESTED})"
            ),
            analyzer_version,
        )
    }

    /// Tracks with embeddings stored under an older analyzer version.
    pub fn tracks_with_stale_embeddings(&self, analyzer_version: i64) -> Result<Vec<AudioSource>> {
        self.query_sources(
            &format!(
                "SELECT {AUDIO_SOURCE_COLUMNS}
                 FROM tracks t
                 INNER JOIN track_embeddings e ON t.id = e.track_id
                 WHERE {PRESENT_IN_HOME} AND e.analyzer_version < ?1"
            ),
            analyzer_version,
        )
    }

    /// The derived track-level mean embedding for one track.
    pub fn mean_embedding(&self, track_id: TrackId) -> Result<Option<Vec<f32>>> {
        let blob: Option<Vec<u8>> = self
            .conn
            .query_row(
                "SELECT mean_embedding FROM track_embeddings WHERE track_id = ?1",
                params![track_id],
                |row| row.get(0),
            )
            .optional()?;
        Ok(blob.map(|b| blob_to_embedding(&b)))
    }

    /// Track-level mean embeddings for every track that has one.
    ///
    /// Mean-pool search and the classifier read this path, so they never touch
    /// the (much larger) per-chunk rows.
    pub fn all_mean_embeddings(&self) -> Result<Vec<(TrackId, Vec<f32>)>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id, mean_embedding FROM track_embeddings")?;
        let rows = stmt.query_map([], |row| {
            let blob: Vec<u8> = row.get(1)?;
            Ok((row.get(0)?, blob_to_embedding(&blob)))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every per-chunk embedding in the library (section-level search).
    pub fn all_chunk_embeddings(&self) -> Result<Vec<TrackChunkEmbedding>> {
        let mut stmt = self.conn.prepare(
            "SELECT track_id, chunk_index, offset_secs, embedding
             FROM embeddings ORDER BY track_id, chunk_index",
        )?;
        let rows = stmt.query_map([], |row| {
            let chunk_index: i64 = row.get(1)?;
            let blob: Vec<u8> = row.get(3)?;
            Ok(TrackChunkEmbedding {
                track_id: row.get(0)?,
                chunk_index: chunk_index as usize,
                offset_secs: row.get(2)?,
                embedding: blob_to_embedding(&blob),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Chunk embeddings for a single track, ordered by chunk index.
    pub fn chunk_embeddings(&self, track_id: TrackId) -> Result<Vec<ChunkEmbedding>> {
        let mut stmt = self.conn.prepare(
            "SELECT chunk_index, offset_secs, embedding
             FROM embeddings WHERE track_id = ?1 ORDER BY chunk_index",
        )?;
        let rows = stmt.query_map(params![track_id], |row| {
            let chunk_index: i64 = row.get(0)?;
            let blob: Vec<u8> = row.get(2)?;
            Ok(ChunkEmbedding {
                chunk_index: chunk_index as usize,
                offset_secs: row.get(1)?,
                embedding: blob_to_embedding(&blob),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Derived track-level embedding summary for one track.
    pub fn info(&self, track_id: TrackId) -> Result<Option<TrackEmbeddingInfo>> {
        Ok(self
            .conn
            .query_row(
                "SELECT homogeneity, chunk_count, analyzer_version
                 FROM track_embeddings WHERE track_id = ?1",
                params![track_id],
                |row| {
                    let chunk_count: i64 = row.get(1)?;
                    Ok(TrackEmbeddingInfo {
                        homogeneity: row.get(0)?,
                        chunk_count: chunk_count as usize,
                        analyzer_version: row.get(2)?,
                    })
                },
            )
            .optional()?)
    }

    fn query_sources(&self, sql: &str, version: i64) -> Result<Vec<AudioSource>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params![version], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Convert an f32 embedding slice to bytes for SQLite BLOB storage.
pub(crate) fn embedding_to_blob(embedding: &[f32]) -> Vec<u8> {
    embedding.iter().flat_map(|f| f.to_le_bytes()).collect()
}

/// Convert SQLite BLOB bytes back to an f32 embedding vector.
pub(crate) fn blob_to_embedding(blob: &[u8]) -> Vec<f32> {
    blob.as_chunks::<4>()
        .0
        .iter()
        .map(|&bytes| f32::from_le_bytes(bytes))
        .collect()
}

//! What matching reads and writes: the prints of new and missing tracks, the
//! merge of a matched pair, and the pairs left unclear.

use anyhow::Result;
use rusqlite::{Connection, params};

use crate::catalog::TrackId;
use crate::embedding::repository::EmbeddingRepository;
use crate::features::fingerprint::Fingerprint;
use crate::song_identity::carry_over_answers::carry_over_answers;
use crate::song_identity::same_song::SongPrint;

/// A track with everything the same-song test needs.
#[derive(Debug, Clone)]
pub struct PrintedTrack {
    pub id: TrackId,
    pub path: String,
    pub print: SongPrint,
}

/// Columns a matched missing track takes from the new track.
const HOME_COLUMNS: &str = "path, title, artist, album, genre, bpm, key, rating, custom_tags,
    color_label, play_count, duration_secs, file_hash, album_artist, composer, year,
    track_number, disc_number, home_track_id";

/// What was measured from a track's audio file. What the user gave a track is
/// carried over apart, by [`carry_over_answers`].
const MEASURED_TABLES: [&str; 6] = [
    "audio_features",
    "intensity_curves",
    "fingerprints",
    "embeddings",
    "track_embeddings",
    "muq_track_embeddings",
];

pub struct MatchRepository<'a> {
    conn: &'a Connection,
}

impl<'a> MatchRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Shown tracks not yet compared, once they have a fingerprint and CLAP.
    pub fn new_tracks(&self) -> Result<Vec<PrintedTrack>> {
        self.printed("t.present_in_home = 1 AND t.id NOT IN (SELECT track_id FROM match_checked)")
    }

    pub fn missing_tracks(&self) -> Result<Vec<PrintedTrack>> {
        self.printed("t.present_in_home = 0")
    }

    fn printed(&self, filter: &str) -> Result<Vec<PrintedTrack>> {
        let sql = format!(
            "SELECT t.id, t.path, t.duration_secs, f.fingerprint
             FROM tracks t INNER JOIN fingerprints f ON f.track_id = t.id
             WHERE {filter} AND t.duration_secs IS NOT NULL ORDER BY t.id"
        );
        let rows: Vec<(TrackId, String, f64, Vec<u8>)> = self
            .conn
            .prepare(&sql)?
            .query_map([], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        let embeddings = EmbeddingRepository::new(self.conn);
        let mut tracks = Vec::new();
        for (id, path, duration_secs, blob) in rows {
            let Some(clap) = embeddings.mean_embedding(id)? else {
                continue;
            };
            let fingerprint = Fingerprint::from_blob(&blob);
            tracks.push(PrintedTrack {
                id,
                path,
                print: SongPrint {
                    fingerprint,
                    duration_secs,
                    clap,
                },
            });
        }
        Ok(tracks)
    }

    pub fn mark_checked(&self, tracks: &[TrackId]) -> Result<()> {
        let mut insert = self
            .conn
            .prepare("INSERT OR IGNORE INTO match_checked (track_id) VALUES (?1)")?;
        for track in tracks {
            insert.execute([track])?;
        }
        Ok(())
    }

    /// The missing track takes the new track's place in the home;
    /// the new track is deleted, once its measurements have replaced the
    /// missing one's and its answers have joined them. It is hidden if the user
    /// hid either.
    pub fn merge(&self, missing: TrackId, new: TrackId) -> Result<()> {
        self.replace_measurements(missing, new)?;
        carry_over_answers(self.conn, missing, new)?;
        self.conn.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS merging AS SELECT * FROM tracks WHERE 0",
        )?;
        self.conn.execute("DELETE FROM temp.merging", [])?;
        self.conn.execute(
            "INSERT INTO temp.merging SELECT * FROM tracks WHERE id = ?1",
            [new],
        )?;
        self.conn
            .execute("DELETE FROM tracks WHERE id = ?1", [new])?;
        self.conn.execute(
            &format!(
                "UPDATE tracks SET ({HOME_COLUMNS}) = (SELECT {HOME_COLUMNS} FROM temp.merging),
                     present_in_home = 1,
                     hidden_at = COALESCE(hidden_at, (SELECT hidden_at FROM temp.merging)),
                     updated_at = datetime('now')
                 WHERE id = ?1"
            ),
            [missing],
        )?;
        self.mark_checked(&[missing])
    }

    /// Whatever the new track has not been measured for yet, the missing one
    /// keeps.
    fn replace_measurements(&self, missing: TrackId, new: TrackId) -> Result<()> {
        for table in MEASURED_TABLES {
            self.conn.execute(
                &format!(
                    "DELETE FROM {table} WHERE track_id = ?1
                     AND EXISTS (SELECT 1 FROM {table} WHERE track_id = ?2)"
                ),
                params![missing, new],
            )?;
            self.conn.execute(
                &format!("UPDATE {table} SET track_id = ?1 WHERE track_id = ?2"),
                params![missing, new],
            )?;
        }
        Ok(())
    }

    pub fn add_unclear(&self, missing: TrackId, new: TrackId) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO unclear_matches (hidden_id, new_id) VALUES (?1, ?2)",
            params![missing, new],
        )?;
        Ok(())
    }

    /// Unclear pairs as (missing, new) song names, title or else path.
    pub fn unclear(&self) -> Result<Vec<(String, String)>> {
        let mut stmt = self.conn.prepare(
            "SELECT COALESCE(h.title, h.path), COALESCE(n.title, n.path)
             FROM unclear_matches u
             INNER JOIN tracks h ON h.id = u.hidden_id
             INNER JOIN tracks n ON n.id = u.new_id
             WHERE h.present_in_home = 0
             ORDER BY 2",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

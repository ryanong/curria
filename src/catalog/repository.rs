//! Persistence for the catalog's `tracks` table. Labels are read and written
//! through [`LabelRepository`](crate::catalog::LabelRepository); here they only
//! select tracks.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use std::collections::{HashMap, HashSet};

use crate::catalog::song_key::SongKey;
use crate::catalog::track::{AudioSource, Track, TrackId, TrackTags};
use crate::catalog::track_metadata::TrackMetadata;

/// Columns of `tracks`, in the order [`row_to_track`] expects them.
const TRACK_COLUMNS: &[&str] = &[
    "id",
    "path",
    "title",
    "artist",
    "album",
    "album_artist",
    "composer",
    "genre",
    "year",
    "track_number",
    "disc_number",
    "bpm",
    "key",
    "rating",
    "custom_tags",
    "color_label",
    "play_count",
    "duration_secs",
    "file_hash",
];

/// The catalog's published read view — the only `tracks` columns another
/// context may read, in the order [`row_to_audio_source`] expects them.
pub(crate) const AUDIO_SOURCE_COLUMNS: &str = "t.id, t.path, t.duration_secs";

/// The condition for work on tracks, such as analysis and training: a track
/// the last sync no longer found in the home keeps its data but takes no part.
pub(crate) const PRESENT_IN_HOME: &str = "t.present_in_home = 1";

/// The condition for what the user is offered: in the home, and not hidden by
/// the user. Hidden tracks are still worked on, under [`PRESENT_IN_HOME`].
pub(crate) const SHOWN: &str = "t.present_in_home = 1 AND t.hidden_at IS NULL";

/// What syncing one track did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncOutcome {
    Added,
    /// Already in the catalog and present.
    Matched,
    /// Was absent from the home and is back.
    Restored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyncedTrack {
    pub id: TrackId,
    pub outcome: SyncOutcome,
}

/// Reads and writes tracks over a borrowed connection. Pass a
/// transaction (which derefs to a connection) to fold writes into a larger
/// unit of work.
pub struct CatalogRepository<'a> {
    conn: &'a Connection,
}

impl<'a> CatalogRepository<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// When the song joined the library, as SQLite wrote it (UTC).
    pub fn added_at(&self, track_id: TrackId) -> Result<String> {
        Ok(self.conn.query_row(
            "SELECT created_at FROM tracks WHERE id = ?1",
            params![track_id],
            |row| row.get(0),
        )?)
    }

    /// Insert or update a track from imported metadata.
    ///
    /// Absent values are left absent: `COALESCE` keeps whatever is already
    /// stored, and nothing is imputed for a missing tag.
    pub fn upsert_track(&self, meta: &TrackMetadata) -> Result<TrackId> {
        self.conn.execute(
            "INSERT INTO tracks (path, title, artist, album, album_artist, composer, genre, year,
                                 track_number, disc_number, bpm, key, rating, custom_tags,
                                 color_label, play_count, duration_secs)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)
             ON CONFLICT(path) DO UPDATE SET
                title        = COALESCE(excluded.title, tracks.title),
                artist       = COALESCE(excluded.artist, tracks.artist),
                album        = COALESCE(excluded.album, tracks.album),
                album_artist = COALESCE(excluded.album_artist, tracks.album_artist),
                composer     = COALESCE(excluded.composer, tracks.composer),
                genre        = COALESCE(excluded.genre, tracks.genre),
                year         = COALESCE(excluded.year, tracks.year),
                track_number = COALESCE(excluded.track_number, tracks.track_number),
                disc_number  = COALESCE(excluded.disc_number, tracks.disc_number),
                bpm          = COALESCE(excluded.bpm, tracks.bpm),
                key          = COALESCE(excluded.key, tracks.key),
                rating       = COALESCE(excluded.rating, tracks.rating),
                custom_tags  = COALESCE(excluded.custom_tags, tracks.custom_tags),
                color_label  = COALESCE(excluded.color_label, tracks.color_label),
                play_count   = COALESCE(excluded.play_count, tracks.play_count),
                duration_secs = COALESCE(excluded.duration_secs, tracks.duration_secs),
                updated_at   = datetime('now')",
            params![
                meta.path,
                meta.title,
                meta.artist,
                meta.album,
                meta.album_artist,
                meta.composer,
                meta.genre,
                meta.year,
                meta.track_number,
                meta.disc_number,
                meta.bpm,
                meta.key,
                meta.rating,
                meta.custom_tags
                    .as_ref()
                    .map(|t| serde_json::to_string(t).unwrap_or_default()),
                meta.color_label,
                meta.play_count,
                meta.duration_secs,
            ],
        )?;

        let id = self.conn.query_row(
            "SELECT id FROM tracks WHERE path = ?1",
            params![meta.path],
            |row| row.get(0),
        )?;
        Ok(id)
    }

    /// The id of the track at `path`, if the library has one.
    pub fn track_id_at(&self, path: &str) -> Result<Option<TrackId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM tracks WHERE path = ?1",
                params![path],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Record a track the home holds: matched by its home ID, else by path,
    /// else added. A match by ID takes the home's current path, so a file the
    /// home relocated keeps its row and everything derived from it.
    pub fn sync_track(&self, home_id: &str, meta: &TrackMetadata) -> Result<SyncedTrack> {
        let by_home_id: Option<(TrackId, String, bool)> = self
            .conn
            .query_row(
                "SELECT id, path, present_in_home FROM tracks WHERE home_track_id = ?1",
                [home_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        let outcome = match by_home_id {
            Some((id, path, present)) => {
                if path != meta.path {
                    self.conn.execute(
                        "UPDATE tracks SET path = ?2 WHERE id = ?1",
                        params![id, meta.path],
                    )?;
                }
                if present {
                    SyncOutcome::Matched
                } else {
                    SyncOutcome::Restored
                }
            }
            None if self.track_id_at(&meta.path)?.is_some() => SyncOutcome::Matched,
            None => SyncOutcome::Added,
        };
        let id = self.upsert_track(meta)?;
        self.conn.execute(
            "UPDATE tracks SET home_track_id = ?2, present_in_home = 1 WHERE id = ?1",
            params![id, home_id],
        )?;
        Ok(SyncedTrack { id, outcome })
    }

    /// Whether the home held the song at the last sync.
    pub fn is_present(&self, track_id: TrackId) -> Result<bool> {
        Ok(self.conn.query_row(
            "SELECT present_in_home = 1 FROM tracks WHERE id = ?1",
            [track_id],
            |row| row.get(0),
        )?)
    }

    /// Mark every present track not in `seen` as absent from the home,
    /// returning how many were.
    pub fn mark_absent_except(&self, seen: &HashSet<TrackId>) -> Result<usize> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM tracks WHERE present_in_home = 1")?;
        let present: Vec<TrackId> = stmt
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut marked = 0;
        for id in present.into_iter().filter(|id| !seen.contains(id)) {
            marked += self
                .conn
                .execute("UPDATE tracks SET present_in_home = 0 WHERE id = ?1", [id])?;
        }
        Ok(marked)
    }

    /// Stop offering a song to the user, until [`Self::show_again`]. One
    /// already hidden keeps its place among the hidden songs.
    pub fn hide(&self, track_id: TrackId) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET hidden_at = strftime('%Y-%m-%d %H:%M:%f', 'now')
             WHERE id = ?1 AND hidden_at IS NULL",
            [track_id],
        )?;
        Ok(())
    }

    pub fn show_again(&self, track_id: TrackId) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET hidden_at = NULL WHERE id = ?1",
            [track_id],
        )?;
        Ok(())
    }

    /// When each hidden track in the home was hidden, as SQLite wrote it (UTC).
    pub fn hidden(&self) -> Result<HashMap<TrackId, String>> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT t.id, t.hidden_at FROM tracks t
             WHERE {PRESENT_IN_HOME} AND t.hidden_at IS NOT NULL"
        ))?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The track the home knows as `home_id`, if present.
    pub fn track_id_for_home_id(&self, home_id: &str) -> Result<Option<TrackId>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM tracks WHERE home_track_id = ?1 AND present_in_home = 1",
                [home_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// The ID the home knows a track by, if it has been synced.
    pub fn home_track_id(&self, track_id: TrackId) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row(
                "SELECT home_track_id FROM tracks WHERE id = ?1",
                [track_id],
                |row| row.get(0),
            )
            .optional()?
            .flatten())
    }

    /// Drop every track's home identity, so the next sync against a newly
    /// chosen home matches tracks by path.
    pub fn forget_home_identities(&self) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET home_track_id = NULL, present_in_home = 1",
            [],
        )?;
        Ok(())
    }

    /// The genre field as it was last read from, or written to, the file.
    pub fn set_genre(&self, track_id: TrackId, genre: &str) -> Result<()> {
        let genre = Some(genre).filter(|genre| !genre.is_empty());
        self.conn.execute(
            "UPDATE tracks SET genre = ?2 WHERE id = ?1",
            params![track_id, genre],
        )?;
        Ok(())
    }

    /// Record the hash of a track's file, as measured when it was ingested.
    pub fn record_file_hash(&self, track_id: TrackId, hash: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET file_hash = ?1, updated_at = datetime('now') WHERE id = ?2",
            params![hash, track_id],
        )?;
        Ok(())
    }

    /// Remove a track from the database (but NOT from disk). Its rows in every
    /// other context go with it through `ON DELETE CASCADE`.
    pub fn remove_track(&self, track_id: TrackId) -> Result<()> {
        self.conn
            .execute("DELETE FROM tracks WHERE id = ?1", params![track_id])?;
        Ok(())
    }

    pub fn track(&self, track_id: TrackId) -> Result<Option<Track>> {
        let sql = format!(
            "SELECT {} FROM tracks t WHERE t.id = ?1",
            track_columns("t.")
        );
        Ok(self
            .conn
            .query_row(&sql, params![track_id], row_to_track)
            .optional()?)
    }

    /// Every track in the home, hidden ones too, in id order.
    pub fn tracks(&self) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {} FROM tracks t WHERE {PRESENT_IN_HOME}",
            track_columns("t.")
        );
        self.query_tracks(&sql, [])
    }

    /// Every track the user has not hidden, in id order.
    pub fn shown_tracks(&self) -> Result<Vec<Track>> {
        let sql = format!("SELECT {} FROM tracks t WHERE {SHOWN}", track_columns("t."));
        self.query_tracks(&sql, [])
    }

    pub fn shown_ids(&self) -> Result<HashSet<TrackId>> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT t.id FROM tracks t WHERE {SHOWN}"))?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Shown tracks that belong to `label`, fully or partly: a fit of 3 or
    /// more, or a suggestion nobody has rated yet.
    pub fn tracks_with_label(&self, label: &str) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             INNER JOIN track_labels l ON t.id = l.track_id
             WHERE l.label = ?1 AND {SHOWN}
               AND (l.fit >= 3 OR (l.fit IS NULL AND l.provenance = 'suggested'))",
            track_columns("t.")
        );
        self.query_tracks(&sql, [label])
    }

    /// Shown tracks nobody has judged for any label, most recently added first.
    pub fn unrated_tracks(&self) -> Result<Vec<Track>> {
        let sql = format!(
            "SELECT {}
             FROM tracks t
             WHERE {SHOWN} AND NOT EXISTS (
                 SELECT 1 FROM track_labels l WHERE l.track_id = t.id AND l.fit IS NOT NULL
             )
             ORDER BY t.id DESC",
            track_columns("t.")
        );
        self.query_tracks(&sql, [])
    }

    /// Tracks nobody has judged for `label`, hidden ones too. A judgment either way removes a track, while an unrated
    /// suggestion does not, since a suggestion is not an answer.
    pub fn tracks_without_fit(&self, label: &str) -> Result<Vec<AudioSource>> {
        let sql = format!(
            "SELECT {AUDIO_SOURCE_COLUMNS}
             FROM tracks t
             WHERE {PRESENT_IN_HOME} AND t.id NOT IN (
                 SELECT track_id FROM track_labels WHERE label = ?1 AND fit IS NOT NULL
             )"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([label], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Every track's audio source: the tracks eligible for classification,
    /// and the full work list when derived data is recomputed from scratch.
    pub fn audio_sources(&self) -> Result<Vec<AudioSource>> {
        let sql = format!("SELECT {AUDIO_SOURCE_COLUMNS} FROM tracks t WHERE {PRESENT_IN_HOME}");
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map([], row_to_audio_source)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Which song each track is a recording of, so copies can be recognised.
    pub fn song_keys(&self) -> Result<HashMap<TrackId, SongKey>> {
        Ok(self
            .tracks()?
            .iter()
            .map(|track| (track.id(), SongKey::of(track)))
            .collect())
    }

    fn query_tracks<P: rusqlite::Params>(&self, sql: &str, params: P) -> Result<Vec<Track>> {
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(params, row_to_track)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

/// Render the track column list, optionally prefixed with a table alias.
fn track_columns(prefix: &str) -> String {
    TRACK_COLUMNS
        .iter()
        .map(|c| format!("{prefix}{c}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn row_to_track(row: &rusqlite::Row) -> rusqlite::Result<Track> {
    Ok(Track {
        source: AudioSource {
            id: row.get(0)?,
            path: row.get(1)?,
            duration_secs: row.get(17)?,
        },
        tags: TrackTags {
            title: row.get(2)?,
            artist: row.get(3)?,
            album: row.get(4)?,
            album_artist: row.get(5)?,
            composer: row.get(6)?,
            genre: row.get(7)?,
            year: row.get(8)?,
            track_number: row.get(9)?,
            disc_number: row.get(10)?,
            bpm: row.get(11)?,
            key: row.get(12)?,
            rating: row.get(13)?,
            custom_tags: row.get(14)?,
            color_label: row.get(15)?,
            play_count: row.get(16)?,
        },
        file_hash: row.get(18)?,
    })
}

/// Read an [`AudioSource`] from the first three columns of a row selected
/// with [`AUDIO_SOURCE_COLUMNS`].
pub(crate) fn row_to_audio_source(row: &rusqlite::Row) -> rusqlite::Result<AudioSource> {
    Ok(AudioSource {
        id: row.get(0)?,
        path: row.get(1)?,
        duration_secs: row.get(2)?,
    })
}

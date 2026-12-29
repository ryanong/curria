//! What the user gave the new copy of a returning song before the two were
//! matched: its tags, set places, sound tags and tempo. The missing track takes
//! them where it has no answer of its own.

use anyhow::Result;
use rusqlite::{Connection, params};

use crate::catalog::TrackId;

/// Tables where a row of the missing track's own stands, and the new track's
/// is otherwise taken over as it is.
const ANSWER_TABLES: [&str; 5] = [
    "set_songs",
    "sound_tag_switches",
    "pending_genre_writes",
    "written_bpms",
    "chosen_tempos",
];

/// Call before the new track is deleted: what is left on it goes with it.
pub fn carry_over_answers(conn: &Connection, missing: TrackId, new: TrackId) -> Result<()> {
    carry_over_ratings(conn, missing, new)?;
    for table in ANSWER_TABLES {
        conn.execute(
            &format!("UPDATE OR IGNORE {table} SET track_id = ?1 WHERE track_id = ?2"),
            params![missing, new],
        )?;
    }
    Ok(())
}

/// Each rated tag moves with its history, so the rating can still be undone.
/// Suggestions are left: the model makes them again.
fn carry_over_ratings(conn: &Connection, missing: TrackId, new: TrackId) -> Result<()> {
    drop_suggestions_rated_on(conn, missing, new)?;
    conn.execute(
        "UPDATE label_events SET track_id = ?1
         WHERE track_id = ?2
           AND label IN (SELECT label FROM track_labels WHERE track_id = ?2 AND fit IS NOT NULL)
           AND label NOT IN (SELECT label FROM track_labels WHERE track_id = ?1)",
        params![missing, new],
    )?;
    conn.execute(
        "UPDATE OR IGNORE track_labels SET track_id = ?1
         WHERE track_id = ?2 AND fit IS NOT NULL",
        params![missing, new],
    )?;
    Ok(())
}

/// A suggestion on the missing track gives way to a rating of the new one.
fn drop_suggestions_rated_on(conn: &Connection, missing: TrackId, new: TrackId) -> Result<()> {
    conn.execute(
        "DELETE FROM track_labels
         WHERE track_id = ?1 AND fit IS NULL
           AND label IN (SELECT label FROM track_labels WHERE track_id = ?2 AND fit IS NOT NULL)",
        params![missing, new],
    )?;
    Ok(())
}

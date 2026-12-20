//! Renaming and deleting a personal tag everywhere its name is kept, and
//! remembering the names given up.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::TrackId;

pub struct TagNames<'a> {
    conn: &'a Connection,
}

impl<'a> TagNames<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// The songs with a row for `tag`, of any fit.
    pub fn songs_of(&self, tag: &str) -> Result<Vec<TrackId>> {
        let mut stmt = self
            .conn
            .prepare("SELECT track_id FROM track_labels WHERE label = ?1")?;
        let rows = stmt.query_map([tag], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Give every row kept under `from` the name `to`, models included.
    /// Several statements; run it inside a transaction.
    pub fn rename(&self, from: &str, to: &str) -> Result<()> {
        for table in [
            "track_labels",
            "label_events",
            "label_scores",
            "training_playlists",
        ] {
            self.conn.execute(
                &format!("UPDATE {table} SET label = ?2 WHERE label = ?1"),
                params![from, to],
            )?;
        }
        self.conn.execute(
            "UPDATE label_readiness SET label = ?2, verdict = json_set(verdict, '$.label', ?2)
             WHERE label = ?1",
            params![from, to],
        )?;
        self.rename_in_models(from, to)
    }

    /// Forget every row kept under `tag`, except its history.
    /// Several statements; run it inside a transaction.
    pub fn delete(&self, tag: &str) -> Result<()> {
        for table in [
            "track_labels",
            "label_scores",
            "label_readiness",
            "training_playlists",
        ] {
            self.conn
                .execute(&format!("DELETE FROM {table} WHERE label = ?1"), [tag])?;
        }
        Ok(())
    }

    pub fn retire(&self, name: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO retired_tags (name) VALUES (?1)",
            [name],
        )?;
        Ok(())
    }

    /// The name is a tag again.
    pub fn unretire(&self, name: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM retired_tags WHERE name = ?1", [name])?;
        Ok(())
    }

    pub fn is_retired(&self, name: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row("SELECT 1 FROM retired_tags WHERE name = ?1", [name], |_| {
                Ok(())
            })
            .optional()?
            .is_some())
    }

    pub fn retired(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare("SELECT name FROM retired_tags")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A model's outputs keep their order, so only the name changes.
    fn rename_in_models(&self, from: &str, to: &str) -> Result<()> {
        let mut stmt = self.conn.prepare("SELECT id, label_map FROM models")?;
        let models: Vec<(i64, String)> = stmt
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (id, label_map) in models {
            let mut names: Vec<String> = serde_json::from_str(&label_map)?;
            if !names.iter().any(|name| name == from) {
                continue;
            }
            for name in names.iter_mut().filter(|name| *name == from) {
                *name = to.to_string();
            }
            self.conn.execute(
                "UPDATE models SET label_map = ?2 WHERE id = ?1",
                params![id, serde_json::to_string(&names)?],
            )?;
        }
        Ok(())
    }
}

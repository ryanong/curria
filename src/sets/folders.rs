//! The folders sets are kept in, and which folder each set is in.

use anyhow::{Result, anyhow, bail};
use rusqlite::{Connection, OptionalExtension, params};

use crate::search::names::fold_words;
use crate::sets::folder_tree::FolderTree;
use crate::sets::set::{SetId, required_name};

/// A folder's identity: the `set_folders.id` primary key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FolderId(pub i64);

/// A folder of sets and other folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetFolder {
    pub id: FolderId,
    pub name: String,
    /// The folder it is in, or none when it is outside any.
    pub parent: Option<FolderId>,
    /// Whether the sidebar shows its contents under it.
    pub is_expanded: bool,
}

pub struct SetFolders<'a> {
    conn: &'a Connection,
}

impl<'a> SetFolders<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Every folder, by name.
    pub fn list(&self) -> Result<Vec<SetFolder>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id, name, parent_id, is_expanded FROM set_folders ORDER BY id")?;
        let rows = stmt.query_map([], |row| {
            Ok(SetFolder {
                id: FolderId(row.get(0)?),
                name: row.get(1)?,
                parent: row.get::<_, Option<i64>>(2)?.map(FolderId),
                is_expanded: row.get(3)?,
            })
        })?;
        let mut folders: Vec<SetFolder> = rows.collect::<rusqlite::Result<_>>()?;
        folders.sort_by_cached_key(|folder| fold_words(&folder.name));
        Ok(folders)
    }

    /// Make a folder in `parent`, or outside any folder.
    pub fn create(&self, name: &str, parent: Option<FolderId>) -> Result<FolderId> {
        self.conn.execute(
            "INSERT INTO set_folders (name, parent_id) VALUES (?1, ?2)",
            params![required_name(name, "folder")?, parent.map(|id| id.0)],
        )?;
        Ok(FolderId(self.conn.last_insert_rowid()))
    }

    pub fn rename(&self, id: FolderId, name: &str) -> Result<()> {
        let updated = self.conn.execute(
            "UPDATE set_folders SET name = ?2 WHERE id = ?1",
            params![id.0, required_name(name, "folder")?],
        )?;
        found(updated, || format!("Folder {} is not stored", id.0))
    }

    /// Keep whether the sidebar shows the folder's contents under it.
    pub fn expand(&self, id: FolderId, is_expanded: bool) -> Result<()> {
        let updated = self.conn.execute(
            "UPDATE set_folders SET is_expanded = ?2 WHERE id = ?1",
            params![id.0, is_expanded],
        )?;
        found(updated, || format!("Folder {} is not stored", id.0))
    }

    /// Move a folder and all it holds into `into`, or outside any folder.
    /// Refuses to put it into itself or a folder inside it.
    pub fn move_folder(&self, id: FolderId, into: Option<FolderId>) -> Result<()> {
        let folders = self.list()?;
        let tree = FolderTree::new(&folders);
        if !tree.can_hold(into, id) {
            let name = tree.find(id).map_or("A folder", |folder| &folder.name);
            bail!("{name} can't go into itself or a folder inside it");
        }
        let updated = self.conn.execute(
            "UPDATE set_folders SET parent_id = ?2 WHERE id = ?1",
            params![id.0, into.map(|into| into.0)],
        )?;
        found(updated, || format!("Folder {} is not stored", id.0))
    }

    /// Move a set into `into`, or outside any folder.
    pub fn move_set(&self, set: SetId, into: Option<FolderId>) -> Result<()> {
        let updated = self.conn.execute(
            "UPDATE sets SET folder_id = ?2 WHERE id = ?1",
            params![set.0, into.map(|into| into.0)],
        )?;
        found(updated, || format!("Set {} is not stored", set.0))
    }

    /// The folder a set is in, if any.
    pub fn folder_of(&self, set: SetId) -> Result<Option<FolderId>> {
        let folder: Option<i64> = self
            .conn
            .query_row(
                "SELECT folder_id FROM sets WHERE id = ?1",
                params![set.0],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| anyhow!("Set {} is not stored", set.0))?;
        Ok(folder.map(FolderId))
    }

    /// Delete a folder, moving what it holds to the folder it was in. Call
    /// inside a transaction, so nothing is left half moved.
    pub fn delete(&self, id: FolderId) -> Result<()> {
        let parent = "(SELECT parent_id FROM set_folders WHERE id = ?1)";
        self.conn.execute(
            &format!("UPDATE sets SET folder_id = {parent} WHERE folder_id = ?1"),
            params![id.0],
        )?;
        self.conn.execute(
            &format!("UPDATE set_folders SET parent_id = {parent} WHERE parent_id = ?1"),
            params![id.0],
        )?;
        let deleted = self
            .conn
            .execute("DELETE FROM set_folders WHERE id = ?1", params![id.0])?;
        found(deleted, || format!("Folder {} is not stored", id.0))
    }
}

fn found(changed: usize, missing: impl FnOnce() -> String) -> Result<()> {
    if changed == 0 {
        bail!(missing());
    }
    Ok(())
}

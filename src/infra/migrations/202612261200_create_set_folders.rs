use anyhow::{Context, Result};
use rusqlite::Connection;

/// Folders the user keeps sets in, and the folder each set is in. A set or
/// folder with none is outside every folder.
pub fn run(conn: &Connection, _: &mut Vec<String>) -> Result<()> {
    conn.execute_batch(
        "
            CREATE TABLE set_folders (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                name        TEXT NOT NULL,
                parent_id   INTEGER REFERENCES set_folders(id) ON DELETE SET NULL,
                is_expanded INTEGER NOT NULL DEFAULT 0
            );
            ALTER TABLE sets
                ADD COLUMN folder_id INTEGER REFERENCES set_folders(id) ON DELETE SET NULL;
            ",
    )
    .context("Failed to create the set folders")?;
    Ok(())
}

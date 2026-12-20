//! Genre tokens the user chose not to make tags. They are not offered again,
//! give no labels, and are left alone by genre write-back.

use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};

use super::genre_tokens;

pub struct IgnoredGenres<'a> {
    conn: &'a Connection,
}

impl<'a> IgnoredGenres<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Ignore a token. Ignoring it again, in any capitals, keeps the first
    /// spelling.
    pub fn ignore(&self, token: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO ignored_genres (token_key, token) VALUES (?1, ?2)",
            params![genre_tokens::key(token), token.trim()],
        )?;
        Ok(())
    }

    pub fn unignore(&self, token: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM ignored_genres WHERE token_key = ?1",
            [genre_tokens::key(token)],
        )?;
        Ok(())
    }

    pub fn is_ignored(&self, token: &str) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM ignored_genres WHERE token_key = ?1",
                [genre_tokens::key(token)],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Every ignored token, as first spelled, in alphabetical order.
    pub fn all(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .conn
            .prepare("SELECT token FROM ignored_genres ORDER BY token_key")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

#[cfg(test)]
mod tests {
    use crate::Library;

    #[test]
    fn an_ignored_token_is_ignored_in_any_capitals() {
        let library = Library::in_memory().unwrap();
        let ignored = library.ignored_genres();

        ignored.ignore(" Electronic ").unwrap();

        assert!(ignored.is_ignored("ELECTRONIC").unwrap());
        assert_eq!(ignored.all().unwrap(), ["Electronic"]);
    }

    #[test]
    fn ignoring_again_keeps_the_first_spelling() {
        let library = Library::in_memory().unwrap();
        let ignored = library.ignored_genres();
        ignored.ignore("Tribal").unwrap();

        ignored.ignore("TRIBAL").unwrap();

        assert_eq!(ignored.all().unwrap(), ["Tribal"]);
    }

    #[test]
    fn an_unignored_token_is_no_longer_ignored() {
        let library = Library::in_memory().unwrap();
        let ignored = library.ignored_genres();
        ignored.ignore("Tribal").unwrap();

        ignored.unignore("tribal").unwrap();

        assert!(!ignored.is_ignored("Tribal").unwrap());
    }
}

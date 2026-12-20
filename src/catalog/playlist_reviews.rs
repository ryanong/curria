//! What the user chose for each home playlist on import review. A playlist
//! with no choice is still waiting for review.

use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension, params};

use crate::catalog::home::HomePlaylistId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistChoice {
    Tag,
    Journey,
    Ignored,
}

impl PlaylistChoice {
    fn as_str(self) -> &'static str {
        match self {
            Self::Tag => "tag",
            Self::Journey => "journey",
            Self::Ignored => "ignored",
        }
    }

    fn parse(text: &str) -> Result<Self> {
        match text {
            "tag" => Ok(Self::Tag),
            "journey" => Ok(Self::Journey),
            "ignored" => Ok(Self::Ignored),
            other => bail!("Unknown playlist review choice '{other}'"),
        }
    }
}

pub struct PlaylistReviews<'a> {
    conn: &'a Connection,
}

impl<'a> PlaylistReviews<'a> {
    pub fn new(conn: &'a Connection) -> Self {
        Self { conn }
    }

    /// Record the choice, replacing any earlier one.
    pub fn choose(&self, playlist: &HomePlaylistId, choice: PlaylistChoice) -> Result<()> {
        self.conn.execute(
            "INSERT INTO playlist_reviews (home_playlist_id, choice) VALUES (?1, ?2)
             ON CONFLICT(home_playlist_id) DO UPDATE SET choice = excluded.choice,
                                                         reviewed_at = datetime('now')",
            params![playlist.0, choice.as_str()],
        )?;
        Ok(())
    }

    pub fn choice(&self, playlist: &HomePlaylistId) -> Result<Option<PlaylistChoice>> {
        let text: Option<String> = self
            .conn
            .query_row(
                "SELECT choice FROM playlist_reviews WHERE home_playlist_id = ?1",
                [&playlist.0],
                |row| row.get(0),
            )
            .optional()?;
        text.as_deref().map(PlaylistChoice::parse).transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Library;

    #[test]
    fn a_playlist_with_no_choice_is_unreviewed() {
        let library = Library::in_memory().unwrap();
        let reviews = PlaylistReviews::new(library.db().conn());

        assert_eq!(reviews.choice(&HomePlaylistId("7".into())).unwrap(), None);
    }

    #[test]
    fn a_later_choice_replaces_an_earlier_one() {
        let library = Library::in_memory().unwrap();
        let reviews = PlaylistReviews::new(library.db().conn());
        let playlist = HomePlaylistId("7".into());
        reviews.choose(&playlist, PlaylistChoice::Ignored).unwrap();

        reviews.choose(&playlist, PlaylistChoice::Tag).unwrap();

        assert_eq!(
            reviews.choice(&playlist).unwrap(),
            Some(PlaylistChoice::Tag)
        );
    }
}

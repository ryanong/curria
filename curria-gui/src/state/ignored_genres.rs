//! Genres the user chose not to make tags, with how many songs carry each.

use curria::ListedTrack;
use curria::catalog::genre_tokens;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoredGenre {
    pub token: String,
    pub songs: usize,
}

/// Each ignored token with the songs whose genre carries it, in the order
/// given.
pub fn ignored_genres(ignored: &[String], tracks: &[ListedTrack]) -> Vec<IgnoredGenre> {
    ignored
        .iter()
        .map(|token| IgnoredGenre {
            token: token.clone(),
            songs: tracks
                .iter()
                .filter(|listed| carries(listed, token))
                .count(),
        })
        .collect()
}

fn carries(listed: &ListedTrack, token: &str) -> bool {
    let genre = listed.track.tags.genre.as_deref().unwrap_or_default();
    genre_tokens::split(genre)
        .iter()
        .any(|carried| genre_tokens::same(carried, token))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;

    fn with_genre(id: i64, genre: &str) -> ListedTrack {
        let mut song = listed(id, &[]);
        song.track.tags.genre = Some(genre.into());
        song
    }

    #[test]
    fn counts_the_songs_carrying_each_ignored_genre_in_any_capitals() {
        let tracks = [
            with_genre(1, "Electronic; House"),
            with_genre(2, "electronic"),
            with_genre(3, "House"),
        ];

        let ignored = ignored_genres(&["Electronic".into()], &tracks);

        assert_eq!(
            ignored,
            [IgnoredGenre {
                token: "Electronic".into(),
                songs: 2
            }]
        );
    }
}

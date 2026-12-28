//! What the Library is narrowed to: the songs by one artist, or from one album.

use curria::catalog::Track;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Narrowing {
    Artist(String),
    Album {
        title: String,
        /// Keeps apart albums that share a title.
        by: Option<String>,
    },
}

impl Narrowing {
    /// `None` when the song does not say its artist.
    pub fn to_artist_of(track: &Track) -> Option<Self> {
        artist(track).map(|name| Self::Artist(name.to_string()))
    }

    /// `None` when the song does not say its album.
    pub fn to_album_of(track: &Track) -> Option<Self> {
        album(track).map(|title| Self::Album {
            title: title.to_string(),
            by: album_artist(track).map(str::to_string),
        })
    }

    pub fn holds(&self, track: &Track) -> bool {
        match self {
            Self::Artist(name) => is_same(artist(track), Some(name)),
            Self::Album { title, by } => {
                is_same(album(track), Some(title)) && is_same(album_artist(track), by.as_deref())
            }
        }
    }

    /// `Harold Budd`, or `The Pearl by Harold Budd`.
    pub fn name(&self) -> String {
        match self {
            Self::Artist(name) => name.clone(),
            Self::Album { title, by: None } => title.clone(),
            Self::Album {
                title,
                by: Some(artist),
            } => format!("{title} by {artist}"),
        }
    }
}

fn artist(track: &Track) -> Option<&str> {
    said(&track.tags.artist)
}

fn album(track: &Track) -> Option<&str> {
    said(&track.tags.album)
}

fn album_artist(track: &Track) -> Option<&str> {
    said(&track.tags.album_artist).or_else(|| artist(track))
}

/// A tag's words, unless it is blank.
fn said(tag: &Option<String>) -> Option<&str> {
    tag.as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
}

fn is_same(one: Option<&str>, other: Option<&str>) -> bool {
    one.map(str::to_lowercase) == other.map(str::to_lowercase)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{by, listed, on_album};

    #[test]
    fn an_artist_is_the_same_in_any_case_and_with_outer_spaces() {
        let budd = Narrowing::Artist("Harold Budd".into());

        assert!(budd.holds(&by(listed(1, &[]), " HAROLD budd ").track));
    }

    #[test]
    fn an_artist_matches_only_by_the_whole_name() {
        let budd = Narrowing::Artist("Harold Budd".into());

        assert!(!budd.holds(&by(listed(1, &[]), "Harold Budd & Brian Eno").track));
    }

    #[test]
    fn a_song_with_a_blank_artist_does_not_say_who_it_is_by() {
        let blank = by(listed(1, &[]), "  ");

        assert_eq!(Narrowing::to_artist_of(&blank.track), None);
    }

    #[test]
    fn an_album_without_an_album_artist_is_by_the_songs_artist() {
        let mut full = on_album(by(listed(1, &[]), "Harold Budd"), "The Pearl");
        full.track.tags.album_artist = Some("Harold Budd".into());
        let lacking = on_album(by(listed(2, &[]), "Harold Budd"), "the pearl");

        let album = Narrowing::to_album_of(&lacking.track).unwrap();

        assert!(album.holds(&full.track));
    }

    #[test]
    fn an_album_by_several_artists_is_held_together_by_its_album_artist() {
        let song_of = |id, artist| {
            let mut song = on_album(by(listed(id, &[]), artist), "Late Night Tales");
            song.track.tags.album_artist = Some("Various Artists".into());
            song
        };

        let album = Narrowing::to_album_of(&song_of(1, "Budd").track).unwrap();

        assert!(album.holds(&song_of(2, "Eno").track));
    }

    #[test]
    fn two_albums_of_one_title_are_kept_apart() {
        let budd = on_album(by(listed(1, &[]), "Harold Budd"), "Remixes");
        let kora = on_album(by(listed(2, &[]), "Kora"), "Remixes");

        let album = Narrowing::to_album_of(&budd.track).unwrap();

        assert!(album.holds(&budd.track));
        assert!(!album.holds(&kora.track));
    }
}

//! The pre-filled guess for a playlist on import review: a crate of songs
//! that share a feel becomes a tag, a set played in order becomes a journey.

use crate::catalog::playlist_reviews::PlaylistChoice;

/// Above this many songs, a plain playlist is more likely a crate than a set.
const CRATE_SIZE: usize = 45;
const SET_FOLDER_WORDS: [&str; 4] = ["set", "sets", "gig", "gigs"];

pub struct PlaylistFacts<'a> {
    pub smart: bool,
    pub name: &'a str,
    pub folder: Option<&'a str>,
    pub songs: usize,
}

pub fn guess(facts: &PlaylistFacts) -> PlaylistChoice {
    if facts.smart {
        return PlaylistChoice::Tag;
    }
    if holds_a_date(facts.name) || facts.folder.is_some_and(is_set_folder) {
        return PlaylistChoice::Journey;
    }
    if facts.songs > CRATE_SIZE {
        return PlaylistChoice::Tag;
    }
    PlaylistChoice::Journey
}

/// A year on its own (`2025`), or day, month and year (`02.11.25`).
fn holds_a_date(name: &str) -> bool {
    let numbers: Vec<&str> = name
        .split(|c: char| !c.is_ascii_digit())
        .filter(|run| !run.is_empty())
        .collect();
    numbers.iter().any(|run| is_year(run)) || numbers.len() >= 3
}

fn is_year(run: &str) -> bool {
    run.len() == 4 && (run.starts_with("19") || run.starts_with("20"))
}

fn is_set_folder(folder: &str) -> bool {
    folder
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| SET_FOLDER_WORDS.contains(&word.to_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(name: &str, songs: usize) -> PlaylistFacts<'_> {
        PlaylistFacts {
            smart: false,
            name,
            folder: None,
            songs,
        }
    }

    #[test]
    fn a_smart_playlist_is_a_tag() {
        let facts = PlaylistFacts {
            smart: true,
            name: "2025 favourites",
            folder: None,
            songs: 10,
        };

        assert_eq!(guess(&facts), PlaylistChoice::Tag);
    }

    #[test]
    fn a_dated_playlist_is_a_journey() {
        assert_eq!(
            guess(&plain("2025-11-02 Sunday Wave", 70)),
            PlaylistChoice::Journey
        );
    }

    #[test]
    fn a_short_numeric_date_is_a_date() {
        assert_eq!(guess(&plain("Wave 02.11.25", 70)), PlaylistChoice::Journey);
    }

    #[test]
    fn a_playlist_in_a_sets_folder_is_a_journey() {
        let facts = PlaylistFacts {
            smart: false,
            name: "Sunday Wave",
            folder: Some("My Gigs"),
            songs: 120,
        };

        assert_eq!(guess(&facts), PlaylistChoice::Journey);
    }

    #[test]
    fn a_large_plain_playlist_is_a_tag() {
        assert_eq!(guess(&plain("Afro", 120)), PlaylistChoice::Tag);
    }

    #[test]
    fn a_small_plain_playlist_is_a_journey() {
        assert_eq!(guess(&plain("Afro", 45)), PlaylistChoice::Journey);
    }

    #[test]
    fn a_number_in_a_name_is_not_a_date() {
        assert_eq!(guess(&plain("Top 100", 120)), PlaylistChoice::Tag);
    }

    #[test]
    fn a_folder_word_inside_another_word_does_not_count() {
        let facts = PlaylistFacts {
            smart: false,
            name: "Afro",
            folder: Some("Sunsets"),
            songs: 120,
        };

        assert_eq!(guess(&facts), PlaylistChoice::Tag);
    }
}

//! The songs of a personal tag: those the user gave it, and those the model
//! suggests for it.

use std::collections::HashSet;

use curria::ListedTrack;
use curria::catalog::song_key::SongKey;
use curria::catalog::{Label, TrackId};

use super::Answer;

/// The answer a song stands at for a tag, `None` while only suggested.
pub fn answer_for(song: &ListedTrack, tag: &str) -> Option<Answer> {
    let label = label_of(song, tag)?;
    if label.is_positive() {
        Some(Answer::Yes)
    } else if label.is_partly() {
        Some(Answer::Partly)
    } else {
        label.fit.map(|_| Answer::No)
    }
}

/// Whether the song has the tag, fully or partly. A suggestion is not enough.
pub fn has_tag(song: &ListedTrack, tag: &str) -> bool {
    matches!(answer_for(song, tag), Some(Answer::Yes | Answer::Partly))
}

/// Every song that has the tag, in library order.
pub fn songs_with(tag: &str, tracks: &[ListedTrack]) -> Vec<ListedTrack> {
    tracks
        .iter()
        .filter(|song| has_tag(song, tag))
        .cloned()
        .collect()
}

/// The songs suggested for the tag, least sure first. Copies of one song are
/// listed once, and not at all when any of them is answered. Hidden songs are
/// not listed, but their answers speak for their copies.
pub fn suggested_for(tag: &str, tracks: &[ListedTrack]) -> Vec<TrackId> {
    let mut suggested: Vec<&ListedTrack> = tracks
        .iter()
        .filter(|song| !song.is_hidden() && is_suggested(song, tag))
        .collect();
    suggested.sort_by(|a, b| sureness(a, tag).total_cmp(&sureness(b, tag)));
    let mut spoken_for: HashSet<SongKey> = tracks
        .iter()
        .filter(|song| answer_for(song, tag).is_some())
        .map(|song| SongKey::of(&song.track))
        .collect();
    suggested
        .into_iter()
        .filter(|song| spoken_for.insert(SongKey::of(&song.track)))
        .map(|song| song.track.id())
        .collect()
}

fn label_of<'a>(song: &'a ListedTrack, tag: &str) -> Option<&'a Label> {
    song.labels.iter().find(|label| label.name == tag)
}

fn is_suggested(song: &ListedTrack, tag: &str) -> bool {
    label_of(song, tag).is_some_and(|label| label.fit.is_none() && label.belongs())
}

/// From 0 (a coin toss) to 1 (certain).
fn sureness(song: &ListedTrack, tag: &str) -> f64 {
    song.scores
        .get(tag)
        .map_or(0.0, |score| (score.score - 0.5).abs() * 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, with_fit, with_score, with_suggestion};

    const TAG: &str = "FLOWING";

    fn suggested(id: i64, score: f64) -> ListedTrack {
        with_score(with_suggestion(listed(id, &[]), TAG), TAG, score, false)
    }

    fn titled(mut song: ListedTrack, title: &str) -> ListedTrack {
        song.track.tags.title = Some(title.into());
        song
    }

    fn ids(songs: &[ListedTrack]) -> Vec<i64> {
        songs.iter().map(|song| song.track.id().0).collect()
    }

    #[test]
    fn only_songs_answered_yes_or_partly_have_the_tag() {
        let yes = with_fit(listed(1, &[]), TAG, 5);
        let partly = with_fit(listed(2, &[]), TAG, 3);
        let no = with_fit(listed(3, &[]), TAG, 1);
        let untagged = listed(5, &[]);

        let songs = songs_with(TAG, &[yes, partly, no, suggested(4, 0.9), untagged]);

        assert_eq!(ids(&songs), [1, 2]);
    }

    #[test]
    fn a_song_given_by_a_playlist_or_genre_has_the_tag() {
        let mut given = with_fit(listed(1, &[]), TAG, 5);
        given.labels[0].reviewed = false;

        assert_eq!(ids(&songs_with(TAG, &[given])), [1]);
    }

    #[test]
    fn the_least_sure_suggestions_come_first() {
        let songs = suggested_for(TAG, &[suggested(1, 0.95), suggested(2, 0.55)]);

        assert_eq!(songs, [TrackId(2), TrackId(1)]);
    }

    #[test]
    fn answered_songs_are_not_suggested() {
        let no = with_fit(listed(1, &[]), TAG, 1);

        assert_eq!(suggested_for(TAG, &[no, suggested(2, 0.6)]), [TrackId(2)]);
    }

    #[test]
    fn copies_of_a_song_are_suggested_once_as_the_least_sure() {
        let sure = titled(suggested(1, 0.9), "Vernal");
        let unsure = titled(suggested(2, 0.6), "Vernal");

        assert_eq!(suggested_for(TAG, &[sure, unsure]), [TrackId(2)]);
    }

    #[test]
    fn a_song_with_an_answered_copy_is_not_suggested() {
        let answered = titled(with_fit(listed(1, &[]), TAG, 1), "Vernal");
        let copy = titled(suggested(2, 0.6), "Vernal");

        assert_eq!(suggested_for(TAG, &[answered, copy]), []);
    }

    #[test]
    fn a_suggestion_has_no_answer() {
        assert_eq!(answer_for(&suggested(1, 0.6), TAG), None);
    }
}

//! The songs of an open personal tag: those the user gave it and those the
//! model suggests, least sure first, so the answers that teach most come
//! first.

use curria::ListedTrack;
use curria::catalog::Label;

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

/// Every song with a row for `tag`, least sure first. Ties keep library order.
pub fn tag_songs(tag: &str, tracks: &[ListedTrack]) -> Vec<ListedTrack> {
    let mut songs: Vec<&ListedTrack> = tracks
        .iter()
        .filter(|song| label_of(song, tag).is_some())
        .collect();
    songs.sort_by(|a, b| sureness(a, tag).total_cmp(&sureness(b, tag)));
    songs.into_iter().cloned().collect()
}

fn label_of<'a>(song: &'a ListedTrack, tag: &str) -> Option<&'a Label> {
    song.labels.iter().find(|label| label.name == tag)
}

/// From 0 (a coin toss) to 1 (the user said so).
fn sureness(song: &ListedTrack, tag: &str) -> f64 {
    let label = label_of(song, tag).expect("only songs with the tag are ordered");
    match (answer_for(song, tag), label.reviewed) {
        (Some(Answer::Partly), _) => 0.5,
        (Some(_), true) => 1.0,
        // Given by a playlist or a genre, not judged by the user.
        (Some(_), false) => 0.75,
        (None, _) => song
            .scores
            .get(tag)
            .map_or(0.0, |score| (score.score - 0.5).abs() * 2.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, with_fit, with_score, with_suggestion};

    const TAG: &str = "FLOWING";

    fn ids(songs: &[ListedTrack]) -> Vec<i64> {
        songs.iter().map(|song| song.track.id().0).collect()
    }

    #[test]
    fn the_least_sure_songs_come_first() {
        let yes = with_fit(listed(1, &[]), TAG, 5);
        let partly = with_fit(listed(2, &[]), TAG, 3);
        let clear_suggestion = with_score(with_suggestion(listed(3, &[]), TAG), TAG, 0.95, false);
        let toss_up = with_score(with_suggestion(listed(4, &[]), TAG), TAG, 0.55, false);
        let untagged = listed(5, &[]);

        let songs = tag_songs(TAG, &[yes, partly, clear_suggestion, toss_up, untagged]);

        assert_eq!(ids(&songs), [4, 2, 3, 1]);
    }

    #[test]
    fn a_song_answered_no_stays_listed_with_its_answer() {
        let no = with_fit(listed(1, &[]), TAG, 1);

        let songs = tag_songs(TAG, &[no]);

        assert_eq!(answer_for(&songs[0], TAG), Some(Answer::No));
    }

    #[test]
    fn a_suggestion_has_no_answer() {
        let suggested = with_suggestion(listed(1, &[]), TAG);

        assert_eq!(answer_for(&suggested, TAG), None);
    }
}

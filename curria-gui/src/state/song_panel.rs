//! The song details panel: what it asks the library for about the selected
//! song, and the tag suggestions it lists.

use curria::catalog::TrackId;
use curria::{ListedTrack, SongDetails, SongSound};

use super::Answer;
use super::tag_songs::{answer_for, has_tag};
use crate::workers::RequestId;

/// A tag beside a song with how alike they are, from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Likeness {
    pub tag: String,
    pub likeness: f32,
    /// The user said the song does not have the tag.
    pub answered_no: bool,
}

impl Likeness {
    /// "71%", or "71% · No" when the user answered No.
    pub fn words(&self) -> String {
        let percent = percent(self.likeness);
        if self.answered_no {
            format!("{percent} · No")
        } else {
            percent
        }
    }
}

/// "71%" for a likeness of 0.71.
pub fn percent(likeness: f32) -> String {
    format!("{}%", (likeness.clamp(0.0, 1.0) * 100.0).round())
}

#[derive(Default)]
pub struct SongPanel {
    request: Option<(RequestId, TrackId)>,
    details: Option<SongDetails>,
}

impl SongPanel {
    /// Ask again for `track` unless its details are here or on the way.
    pub fn needs(&self, track: TrackId) -> bool {
        let asked = self.request.is_some_and(|(_, asked)| asked == track);
        !asked && self.details_of(track).is_none()
    }

    pub fn awaiting(&mut self, request: RequestId, track: TrackId) {
        self.request = Some((request, track));
    }

    pub fn receive(&mut self, request: RequestId, details: SongDetails) {
        if self.request.is_some_and(|(asked, _)| asked == request) {
            self.request = None;
            self.details = Some(details);
        }
    }

    /// Forget the details, so the next look asks again after a change.
    pub fn forget(&mut self) {
        self.details = None;
        self.request = None;
    }

    pub fn details_of(&self, track: TrackId) -> Option<&SongDetails> {
        self.details
            .as_ref()
            .filter(|details| details.track_id == track)
    }
}

/// With nothing typed, the song's unrated suggestions. While typing, the
/// user's tags that contain the words and the song does not have, those
/// answered No too. Most alike first either way.
pub fn personal_suggestions(song: &ListedTrack, tags: &[String], typed: &str) -> Vec<Likeness> {
    let typed = typed.trim().to_lowercase();
    let mut suggestions: Vec<Likeness> = if typed.is_empty() {
        song.labels
            .iter()
            .filter(|label| label.fit.is_none() && label.belongs())
            .map(|label| likeness(song, &label.name))
            .collect()
    } else {
        tags.iter()
            .filter(|tag| tag.to_lowercase().contains(&typed))
            .filter(|tag| !has_tag(song, tag))
            .map(|tag| likeness(song, tag))
            .collect()
    };
    suggestions.sort_by(|a, b| b.likeness.total_cmp(&a.likeness));
    suggestions
}

/// With nothing typed, the saved sound tags the song lacks. While typing,
/// those that contain the words. Most alike first either way.
pub fn sound_suggestions<'a>(sounds: &'a [SongSound], typed: &str) -> Vec<&'a SongSound> {
    let typed = typed.trim().to_lowercase();
    sounds
        .iter()
        .filter(|sound| !sound.has_sound)
        .filter(|sound| sound.term.to_lowercase().contains(&typed))
        .collect()
}

fn likeness(song: &ListedTrack, tag: &str) -> Likeness {
    Likeness {
        tag: tag.to_string(),
        likeness: song.scores.get(tag).map_or(0.0, |score| score.score as f32),
        answered_no: answer_for(song, tag) == Some(Answer::No),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, with_fit, with_score, with_suggestion};

    fn tags(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn sound(term: &str, likeness: f32, has_sound: bool) -> SongSound {
        SongSound {
            term: term.into(),
            likeness,
            has_sound,
        }
    }

    #[test]
    fn typing_lists_the_matching_tags_most_alike_first() {
        let song = with_score(listed(1, &[]), "STILL", 0.3, false);
        let song = with_score(song, "STACATO", 0.6, false);

        let found = personal_suggestions(&song, &tags(&["STILL", "STACATO", "FLOWING"]), "st");

        let names: Vec<_> = found.iter().map(|found| found.tag.as_str()).collect();
        assert_eq!(names, ["STACATO", "STILL"]);
    }

    #[test]
    fn typing_leaves_out_tags_the_song_already_has() {
        let song = with_fit(listed(1, &[]), "STILL", 5);

        let found = personal_suggestions(&song, &tags(&["STILL", "STACATO"]), "st");

        let names: Vec<_> = found.iter().map(|found| found.tag.as_str()).collect();
        assert_eq!(names, ["STACATO"]);
    }

    #[test]
    fn typing_finds_a_tag_answered_no_and_marks_it() {
        let song = with_score(with_fit(listed(1, &[]), "STILL", 1), "STILL", 0.3, false);

        let found = personal_suggestions(&song, &tags(&["STILL"]), "still");

        assert_eq!(found[0].words(), "30% · No");
    }

    #[test]
    fn a_tag_answered_no_is_not_listed_with_nothing_typed() {
        let song = with_fit(listed(1, &[]), "STILL", 1);

        assert_eq!(personal_suggestions(&song, &tags(&["STILL"]), ""), []);
    }

    #[test]
    fn with_nothing_typed_the_songs_suggestions_are_listed_most_alike_first() {
        let song = with_suggestion(with_suggestion(listed(1, &[]), "STILL"), "LYRICAL");
        let song = with_score(
            with_score(song, "STILL", 0.2, false),
            "LYRICAL",
            0.71,
            false,
        );

        let found = personal_suggestions(&song, &tags(&["STILL", "LYRICAL"]), "");

        assert_eq!(found[0].tag, "LYRICAL");
        assert_eq!(found[0].words(), "71%");
    }

    #[test]
    fn sound_suggestions_leave_out_sounds_the_song_has() {
        let sounds = vec![
            sound("piano", 0.5, true),
            sound("female vocal", 0.33, false),
        ];

        let found = sound_suggestions(&sounds, "");

        assert_eq!(found, vec![&sounds[1]]);
    }

    #[test]
    fn typing_narrows_the_sound_suggestions() {
        let sounds = vec![
            sound("female vocal", 0.33, false),
            sound("tribal drums", 0.2, false),
        ];

        let found = sound_suggestions(&sounds, "VOC");

        assert_eq!(found, vec![&sounds[0]]);
    }
}

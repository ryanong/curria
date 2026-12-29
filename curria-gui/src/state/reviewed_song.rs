use std::collections::BTreeMap;

use curria::ListedTrack;
use curria::catalog::{Fit, TrackId};

use super::Answer;

/// A song waiting to be rated, with an answer filled in for each suggested tag.
/// The answers are not ratings until the user confirms them.
#[derive(Debug, Clone)]
pub struct ReviewedSong {
    listed: ListedTrack,
    /// A tag that is missing here is a no.
    answers: BTreeMap<String, Answer>,
    /// The user changed an answer since it was filled in or confirmed.
    pub(super) changed: bool,
    pub(super) standing: Standing,
}

/// Whether a song still needs an answer. One that does not stays in the list
/// until the app restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Waiting,
    /// Passed over: still without a rating, but it does not come up by itself.
    Skipped,
    Confirmed,
    /// Rated in another part of the app.
    RatedElsewhere,
}

impl ReviewedSong {
    pub fn new(listed: ListedTrack) -> Self {
        Self {
            answers: answers_of(&listed),
            listed,
            changed: false,
            standing: Standing::Waiting,
        }
    }

    pub fn id(&self) -> TrackId {
        self.listed.track.id()
    }

    pub fn listed(&self) -> &ListedTrack {
        &self.listed
    }

    pub fn answer_for(&self, tag: &str) -> Answer {
        self.answers.get(tag).copied().unwrap_or(Answer::No)
    }

    pub fn has_suggestions(&self) -> bool {
        self.listed
            .labels
            .iter()
            .any(|label| label.fit.is_none() && label.belongs())
    }

    pub fn standing(&self) -> Standing {
        self.standing
    }

    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Without a rating, skipped or not.
    pub fn is_unrated(&self) -> bool {
        matches!(self.standing, Standing::Waiting | Standing::Skipped)
    }

    /// Rated, with nothing changed since.
    pub fn is_settled(&self) -> bool {
        !self.is_unrated() && !self.changed
    }

    /// Without suggestions, one click in the list would say no to every tag unheard.
    pub fn can_be_confirmed_from_the_list(&self) -> bool {
        match self.standing {
            Standing::Waiting | Standing::Skipped => self.has_suggestions(),
            Standing::Confirmed | Standing::RatedElsewhere => self.changed,
        }
    }

    /// "STACATO, partly FLOWING": what confirming would say the song is.
    pub fn summary(&self, tags: &[String]) -> String {
        summarize_answers(tags, |tag| self.answer_for(tag))
    }

    pub(super) fn step(&mut self, tag: &str) {
        self.answer(tag, self.answer_for(tag).next());
    }

    pub(super) fn answer(&mut self, tag: &str, answer: Answer) {
        self.answers.insert(tag.to_string(), answer);
        self.changed = true;
    }

    pub(super) fn ratings(&self, tags: &[String]) -> Vec<(String, Fit)> {
        tags.iter()
            .map(|tag| {
                let fit = Fit::new(self.answer_for(tag).fit()).expect("every answer is a fit");
                (tag.clone(), fit)
            })
            .collect()
    }

    /// Show the song's tempo as it is now, and its intensity, which follows it.
    pub(super) fn take_tempo(&mut self, latest: &ListedTrack) {
        self.listed.tempo = latest.tempo;
        self.listed.intensity = latest.intensity;
    }

    /// Take the latest suggestions, unless the user has changed an answer.
    pub(super) fn refresh(&mut self, latest: ListedTrack) {
        if self.changed {
            return;
        }
        self.answers = answers_of(&latest);
        self.listed = latest;
    }
}

pub(super) fn summarize_answers(tags: &[String], answer_for: impl Fn(&str) -> Answer) -> String {
    let answer_for = &answer_for;
    let answered = |answer| tags.iter().filter(move |tag| answer_for(tag) == answer);
    let words: Vec<String> = answered(Answer::Yes)
        .cloned()
        .chain(answered(Answer::Partly).map(|tag| format!("partly {tag}")))
        .collect();
    if words.is_empty() {
        "no tags".into()
    } else {
        words.join(", ")
    }
}

/// What the user said of each tag, or else what curria suggests: yes for a tag
/// it is ready for, partly for one it is not.
fn answers_of(listed: &ListedTrack) -> BTreeMap<String, Answer> {
    listed
        .labels
        .iter()
        .filter(|label| label.belongs())
        .map(|label| {
            let is_partly = label.is_partly() || listed.is_provisional_suggestion(label);
            let answer = if is_partly {
                Answer::Partly
            } else {
                Answer::Yes
            };
            (label.name.clone(), answer)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::{listed, with_score, with_suggestion};

    fn suggested(provisional: bool) -> ReviewedSong {
        let song = with_suggestion(listed(1, &[]), "STILL");
        ReviewedSong::new(with_score(song, "STILL", 0.8, provisional))
    }

    #[test]
    fn a_suggestion_curria_is_ready_for_starts_as_yes_then_partly_then_no() {
        let mut song = suggested(false);
        assert_eq!(song.answer_for("STILL"), Answer::Yes);

        song.step("STILL");
        assert_eq!(song.answer_for("STILL"), Answer::Partly);

        song.step("STILL");
        assert_eq!(song.answer_for("STILL"), Answer::No);
    }

    #[test]
    fn a_suggestion_curria_is_not_ready_for_starts_as_partly_then_no() {
        let mut song = suggested(true);
        assert_eq!(song.answer_for("STILL"), Answer::Partly);

        song.step("STILL");

        assert_eq!(song.answer_for("STILL"), Answer::No);
    }

    #[test]
    fn a_tag_that_is_not_suggested_starts_as_no_then_yes() {
        let mut song = ReviewedSong::new(listed(1, &[]));
        assert_eq!(song.answer_for("STILL"), Answer::No);

        song.step("STILL");

        assert_eq!(song.answer_for("STILL"), Answer::Yes);
    }

    #[test]
    fn the_summary_names_yes_before_partly_and_leaves_out_no() {
        let mut song = ReviewedSong::new(listed(1, &[]));
        song.answer("FLOWING", Answer::Partly);
        song.answer("STACATO", Answer::Yes);
        let tags = ["FLOWING", "STACATO", "STILL"].map(String::from);

        assert_eq!(song.summary(&tags), "STACATO, partly FLOWING");
    }
}

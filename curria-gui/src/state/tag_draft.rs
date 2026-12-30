//! A tag being taught by description or from a playlist. Answers are held
//! here until the user creates the tag or leaves it for later.

use std::collections::BTreeMap;

use curria::HomePlaylistEntry;
use curria::catalog::TrackId;

use super::Answer;
use crate::workers::{ClosestSongs, RequestId};

const SONGS_PER_PAGE: usize = 10;

type Answers = BTreeMap<TrackId, Answer>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TagStep {
    Naming,
    Teaching,
    Created,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeachWay {
    Describe,
    Playlist,
}

/// Where the user goes once their answers are saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterSaving {
    ShowCreated,
    Leave,
    /// To an empty tag.
    StartAnother,
}

/// What to save so the library holds the answers as they are now.
#[derive(Debug, PartialEq, Eq)]
pub struct UnsavedAnswers {
    pub withdrawn: Vec<TrackId>,
    pub ratings: Vec<(TrackId, Answer)>,
}

impl UnsavedAnswers {
    pub fn is_empty(&self) -> bool {
        self.withdrawn.is_empty() && self.ratings.is_empty()
    }
}

#[derive(Clone)]
pub struct TagDraft {
    tag: String,
    /// The tag is in the library, so its name is settled.
    exists: bool,
    step: TagStep,
    problem: Option<String>,
    way: TeachWay,
    playlist: Option<HomePlaylistEntry>,
    search: Option<RequestId>,
    closest: ClosestSongs,
    shown: usize,
    /// The song the number keys answer.
    selected: Option<TrackId>,
    answers: Answers,
    saved: Answers,
    saving: Option<(RequestId, AfterSaving)>,
}

impl Default for TagDraft {
    fn default() -> Self {
        Self::new()
    }
}

impl TagDraft {
    pub fn new() -> Self {
        Self {
            tag: String::new(),
            exists: false,
            step: TagStep::Naming,
            problem: None,
            way: TeachWay::Describe,
            playlist: None,
            search: None,
            closest: ClosestSongs::Found(Vec::new()),
            shown: SONGS_PER_PAGE,
            selected: None,
            answers: Answers::new(),
            saved: Answers::new(),
            saving: None,
        }
    }

    /// Teach a tag the library has, starting from the answers it holds.
    pub fn of_existing(tag: String, answers: impl IntoIterator<Item = (TrackId, Answer)>) -> Self {
        let answers: Answers = answers.into_iter().collect();
        Self {
            tag,
            exists: true,
            step: TagStep::Teaching,
            saved: answers.clone(),
            answers,
            ..Self::new()
        }
    }

    // ── Reading ─────────────────────────────────────────────────────────

    pub fn tag(&self) -> &str {
        &self.tag
    }

    pub fn exists(&self) -> bool {
        self.exists
    }

    pub fn step(&self) -> TagStep {
        self.step
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    pub fn way(&self) -> TeachWay {
        self.way
    }

    pub fn playlist(&self) -> Option<&HomePlaylistEntry> {
        self.playlist.as_ref()
    }

    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    pub fn closest(&self) -> &ClosestSongs {
        &self.closest
    }

    fn closest_songs(&self) -> &[TrackId] {
        match &self.closest {
            ClosestSongs::Found(songs) => songs,
            ClosestSongs::NoneHeard | ClosestSongs::UnreadableWords => &[],
        }
    }

    pub fn shown_songs(&self) -> &[TrackId] {
        let closest = self.closest_songs();
        &closest[..self.shown.min(closest.len())]
    }

    pub fn has_more_songs(&self) -> bool {
        self.shown < self.closest_songs().len()
    }

    pub fn selected(&self) -> Option<TrackId> {
        self.selected
    }

    pub fn answer_for(&self, song: TrackId) -> Option<Answer> {
        self.answers.get(&song).copied()
    }

    pub fn count(&self, answer: Answer) -> usize {
        self.answers
            .values()
            .filter(|given| **given == answer)
            .count()
    }

    /// How far the songs answered Yes reach towards `needed`, from 0 to 1.
    pub fn progress(&self, needed: usize) -> f32 {
        (self.count(Answer::Yes) as f32 / needed.max(1) as f32).min(1.0)
    }

    pub fn is_saving(&self) -> bool {
        self.saving.is_some()
    }

    pub fn can_create(&self) -> bool {
        match self.way {
            _ if self.is_saving() => false,
            TeachWay::Describe => self.count(Answer::Yes) + self.count(Answer::Partly) > 0,
            TeachWay::Playlist => self.playlist.is_some(),
        }
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.search == Some(request) || self.saving.is_some_and(|(saving, _)| saving == request)
    }

    pub fn has_unsaved_answers(&self) -> bool {
        self.answers != self.saved
    }

    /// An answer that changed is withdrawn before the new one is given, so
    /// that clearing it later leaves no earlier answer behind.
    pub fn unsaved_answers(&self) -> UnsavedAnswers {
        let changed = |from: &Answers, to: &Answers| -> Vec<(TrackId, Answer)> {
            from.iter()
                .filter(|(song, answer)| to.get(song) != Some(answer))
                .map(|(song, answer)| (*song, *answer))
                .collect()
        };
        UnsavedAnswers {
            withdrawn: changed(&self.saved, &self.answers)
                .into_iter()
                .map(|(song, _)| song)
                .collect(),
            ratings: changed(&self.answers, &self.saved),
        }
    }

    // ── Naming ──────────────────────────────────────────────────────────

    /// Take a name that is not empty and not one of `taken`, or say why not.
    pub fn name(&mut self, typed: &str, taken: &[String]) {
        let typed = typed.trim();
        self.problem = problem_with(typed, taken);
        if self.problem.is_none() {
            self.tag = typed.to_string();
            self.step = TagStep::Teaching;
        }
    }

    /// Another tag may have taken the name since the user chose it.
    pub fn check_name(&mut self, taken: &[String]) -> bool {
        if self.exists {
            return true;
        }
        self.problem = problem_with(&self.tag, taken);
        if self.problem.is_some() {
            self.step = TagStep::Naming;
        }
        self.problem.is_none()
    }

    /// The tag got songs from elsewhere while it was being linked.
    pub fn name_was_taken(&mut self) {
        self.saving = None;
        self.step = TagStep::Naming;
        self.problem = Some(format!("You already have a tag called {}.", self.tag));
    }

    pub fn change_name(&mut self) {
        if !self.exists && !self.is_saving() {
            self.step = TagStep::Naming;
        }
    }

    pub fn typing_name(&mut self) {
        self.problem = None;
    }

    // ── Teaching ────────────────────────────────────────────────────────

    pub fn teach_by(&mut self, way: TeachWay) {
        self.way = way;
    }

    pub fn choose_playlist(&mut self, playlist: HomePlaylistEntry) {
        self.playlist = Some(playlist);
    }

    pub fn searching(&mut self, request: RequestId) {
        self.search = Some(request);
    }

    pub fn clear_songs(&mut self) {
        self.search = None;
        self.closest = ClosestSongs::Found(Vec::new());
    }

    pub fn receive_songs(&mut self, request: RequestId, closest: ClosestSongs) {
        if self.search != Some(request) {
            return;
        }
        self.search = None;
        self.closest = closest;
        self.shown = SONGS_PER_PAGE;
        self.selected = self.closest_songs().first().copied();
    }

    pub fn show_more_songs(&mut self) {
        self.shown += SONGS_PER_PAGE;
    }

    /// Answer a song, or clear its answer when it is the one given already.
    pub fn answer(&mut self, song: TrackId, answer: Answer) {
        if self.is_saving() {
            return;
        }
        if self.answers.get(&song) == Some(&answer) {
            self.answers.remove(&song);
        } else {
            self.answers.insert(song, answer);
        }
    }

    pub fn select(&mut self, song: TrackId) {
        self.selected = Some(song);
    }

    /// Answer the selected song and select the one after it, showing more
    /// songs when it was the last shown.
    pub fn answer_selected(&mut self, answer: Answer) {
        let Some(song) = self.selected else { return };
        if self.is_saving() {
            return;
        }
        self.answers.insert(song, answer);
        let closest = self.closest_songs();
        let place = closest.iter().position(|shown| *shown == song);
        let Some(next) = place.and_then(|place| closest.get(place + 1)).copied() else {
            return;
        };
        self.selected = Some(next);
        if !self.shown_songs().contains(&next) {
            self.show_more_songs();
        }
    }

    // ── Saving ──────────────────────────────────────────────────────────

    /// The tag is now taught by its playlist, whatever happens to the answers.
    pub fn linked(&mut self) {
        self.exists = true;
    }

    /// The playlist still to be linked to the tag.
    pub fn playlist_to_link(&self) -> Option<&HomePlaylistEntry> {
        self.playlist
            .as_ref()
            .filter(|_| self.way == TeachWay::Playlist && !self.exists)
    }

    pub fn saving(&mut self, request: RequestId, then: AfterSaving) {
        self.saving = Some((request, then));
    }

    /// The answers are in the library. Returns where the user goes next.
    pub fn saved(&mut self) -> Option<AfterSaving> {
        let (_, then) = self.saving.take()?;
        self.saved = self.answers.clone();
        self.exists = true;
        self.step = TagStep::Created;
        Some(then)
    }

    /// The answers are still here, to be saved again.
    pub fn failed(&mut self, request: RequestId) {
        if self.search == Some(request) {
            self.search = None;
        }
        if self.saving.is_some_and(|(saving, _)| saving == request) {
            self.saving = None;
        }
    }

    /// Return to the same songs. Only describing is offered for a tag that
    /// exists: a playlist would need a decision about the songs it has.
    pub fn teach_more(&mut self) {
        self.step = TagStep::Teaching;
        self.way = TeachWay::Describe;
        self.playlist = None;
    }
}

fn problem_with(name: &str, taken: &[String]) -> Option<String> {
    if name.is_empty() {
        return Some("Type a name first.".into());
    }
    let same = |tag: &&String| tag.to_lowercase() == name.to_lowercase();
    taken
        .iter()
        .find(same)
        .map(|tag| format!("You already have a tag called {tag}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEEDED: usize = 50;

    fn taught(songs: i64) -> TagDraft {
        let mut draft = TagDraft::new();
        draft.name("SUNRISE", &[]);
        draft.searching(RequestId(1));
        draft.receive_songs(
            RequestId(1),
            ClosestSongs::Found((1..=songs).map(TrackId).collect()),
        );
        draft
    }

    #[test]
    fn an_empty_name_is_refused() {
        let mut draft = TagDraft::new();

        draft.name("   ", &[]);

        assert_eq!(draft.step(), TagStep::Naming);
        assert_eq!(draft.problem(), Some("Type a name first."));
    }

    #[test]
    fn spaces_around_a_name_are_left_out() {
        let mut draft = TagDraft::new();

        draft.name("  Sunrise ", &[]);

        assert_eq!(draft.step(), TagStep::Teaching);
        assert_eq!(draft.tag(), "Sunrise");
    }

    #[test]
    fn an_existing_tag_in_other_capitals_is_refused() {
        let mut draft = TagDraft::new();

        draft.name("still", &["STILL".into()]);

        assert_eq!(draft.step(), TagStep::Naming);
        assert_eq!(
            draft.problem(),
            Some("You already have a tag called STILL.")
        );
    }

    #[test]
    fn a_new_description_lists_other_songs_and_keeps_the_answers() {
        let mut draft = taught(3);
        draft.answer(TrackId(1), Answer::Yes);
        draft.answer(TrackId(2), Answer::Partly);
        draft.answer(TrackId(3), Answer::No);

        draft.searching(RequestId(2));
        draft.receive_songs(
            RequestId(2),
            ClosestSongs::Found(vec![TrackId(7), TrackId(2)]),
        );

        assert_eq!(draft.shown_songs(), [TrackId(7), TrackId(2)]);
        assert_eq!(draft.answer_for(TrackId(1)), Some(Answer::Yes));
        assert_eq!(draft.answer_for(TrackId(2)), Some(Answer::Partly));
        assert_eq!(draft.answer_for(TrackId(3)), Some(Answer::No));
    }

    #[test]
    fn songs_for_an_earlier_description_are_dropped() {
        let mut draft = TagDraft::new();
        draft.searching(RequestId(1));
        draft.searching(RequestId(2));

        draft.receive_songs(RequestId(1), ClosestSongs::Found(vec![TrackId(1)]));

        assert!(draft.shown_songs().is_empty());
        assert!(draft.is_searching());
    }

    #[test]
    fn the_closest_song_is_selected_first() {
        let draft = taught(3);

        assert_eq!(draft.selected(), Some(TrackId(1)));
    }

    #[test]
    fn answering_the_selected_song_selects_the_next() {
        let mut draft = taught(4);
        draft.select(TrackId(3));

        draft.answer_selected(Answer::Partly);

        assert_eq!(draft.answer_for(TrackId(3)), Some(Answer::Partly));
        assert_eq!(draft.selected(), Some(TrackId(4)));
    }

    #[test]
    fn answering_the_last_shown_song_shows_more() {
        let mut draft = taught(12);
        draft.select(TrackId(10));

        draft.answer_selected(Answer::Yes);

        assert_eq!(draft.shown_songs().len(), 12);
        assert_eq!(draft.selected(), Some(TrackId(11)));
    }

    #[test]
    fn choosing_an_answer_twice_clears_it() {
        let mut draft = taught(1);
        draft.answer(TrackId(1), Answer::Yes);

        draft.answer(TrackId(1), Answer::Yes);

        assert_eq!(draft.answer_for(TrackId(1)), None);
    }

    #[test]
    fn an_answered_song_keeps_its_place() {
        let mut draft = taught(3);

        draft.answer(TrackId(2), Answer::Yes);

        assert_eq!(draft.shown_songs(), [TrackId(1), TrackId(2), TrackId(3)]);
    }

    #[test]
    fn more_songs_are_shown_ten_at_a_time() {
        let mut draft = taught(12);
        assert_eq!(draft.shown_songs().len(), 10);

        draft.show_more_songs();

        assert_eq!(draft.shown_songs().len(), 12);
        assert!(!draft.has_more_songs());
    }

    #[test]
    fn only_yes_fills_the_progress() {
        let mut draft = taught(5);
        draft.answer(TrackId(1), Answer::Yes);
        draft.answer(TrackId(2), Answer::Yes);
        draft.answer(TrackId(3), Answer::Yes);
        draft.answer(TrackId(4), Answer::Partly);
        draft.answer(TrackId(5), Answer::No);

        assert_eq!(draft.progress(NEEDED), 3.0 / 50.0);
    }

    #[test]
    fn the_progress_stops_at_full() {
        let mut draft = taught(0);
        for song in 1..=60 {
            draft.answer(TrackId(song), Answer::Yes);
        }

        assert_eq!(draft.progress(NEEDED), 1.0);
    }

    #[test]
    fn a_tag_cannot_be_created_from_no_alone() {
        let mut draft = taught(1);

        draft.answer(TrackId(1), Answer::No);

        assert!(!draft.can_create());
    }

    #[test]
    fn a_tag_can_be_created_from_one_partly() {
        let mut draft = taught(1);

        draft.answer(TrackId(1), Answer::Partly);

        assert!(draft.can_create());
    }

    #[test]
    fn teaching_it_more_returns_to_the_same_songs_and_answers() {
        let mut draft = taught(2);
        draft.answer(TrackId(1), Answer::Yes);
        draft.saving(RequestId(2), AfterSaving::ShowCreated);
        draft.saved();

        draft.teach_more();

        assert_eq!(draft.step(), TagStep::Teaching);
        assert_eq!(draft.shown_songs(), [TrackId(1), TrackId(2)]);
        assert_eq!(draft.answer_for(TrackId(1)), Some(Answer::Yes));
    }

    #[test]
    fn only_what_changed_since_the_last_save_is_saved() {
        let mut draft = TagDraft::of_existing(
            "SUNRISE".into(),
            [
                (TrackId(1), Answer::Yes),
                (TrackId(2), Answer::Yes),
                (TrackId(3), Answer::Yes),
            ],
        );
        draft.answer(TrackId(2), Answer::No);
        draft.answer(TrackId(3), Answer::Yes);
        draft.answer(TrackId(4), Answer::Partly);

        assert_eq!(
            draft.unsaved_answers(),
            UnsavedAnswers {
                withdrawn: vec![TrackId(2), TrackId(3)],
                ratings: vec![(TrackId(2), Answer::No), (TrackId(4), Answer::Partly)],
            }
        );
    }

    #[test]
    fn a_failed_save_keeps_the_answers_to_save_again() {
        let mut draft = taught(1);
        draft.answer(TrackId(1), Answer::Yes);
        draft.saving(RequestId(2), AfterSaving::Leave);

        draft.failed(RequestId(2));

        assert!(draft.has_unsaved_answers());
        assert!(draft.can_create());
    }
}

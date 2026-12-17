use std::sync::Arc;

use curria::ListedTrack;
use curria::catalog::TrackId;

use super::Answer;
use crate::workers::RequestId;

/// How many songs a run asks about, when that many are left.
pub const SONGS_PER_RUN: usize = 10;

/// What became of a song in a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Answered(Answer),
    Skipped,
    /// Its file was missing or unreadable, so it was never asked about.
    Unplayable,
}

/// A short run of songs asked about for one tag. The songs are held as they
/// were when the run started, so nothing that happens meanwhile changes them.
#[derive(Clone)]
pub struct TeachRun {
    request: Option<RequestId>,
    tag: String,
    songs: Arc<[ListedTrack]>,
    /// One for each song; `None` while it is still to be asked about.
    verdicts: Vec<Option<Verdict>>,
    /// The current song, or the end of the songs once none is left to ask about.
    position: usize,
}

impl TeachRun {
    pub fn awaiting(request: RequestId, tag: String) -> Self {
        Self {
            request: Some(request),
            tag,
            songs: Arc::default(),
            verdicts: Vec::new(),
            position: 0,
        }
    }

    pub fn owns(&self, request: RequestId) -> bool {
        self.request == Some(request)
    }

    pub fn receive(&mut self, songs: Vec<ListedTrack>) {
        self.verdicts = vec![None; songs.len()];
        self.songs = songs.into();
        self.request = None;
    }

    pub fn is_loading(&self) -> bool {
        self.request.is_some()
    }

    pub fn tag(&self) -> &str {
        &self.tag
    }

    /// Fewer songs were left to ask about than a run usually has.
    pub fn is_short(&self) -> bool {
        self.songs.len() < SONGS_PER_RUN
    }

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    pub fn current(&self) -> Option<&ListedTrack> {
        self.songs.get(self.position)
    }

    pub fn current_verdict(&self) -> Option<Verdict> {
        self.verdicts.get(self.position).copied().flatten()
    }

    /// Every song of the run with what became of it, always in the same order.
    pub fn songs(&self) -> impl Iterator<Item = (&ListedTrack, Option<Verdict>)> {
        self.songs.iter().zip(self.verdicts.iter().copied())
    }

    /// How many songs are still to be asked about, the current one included.
    pub fn songs_left(&self) -> usize {
        self.verdicts
            .iter()
            .filter(|verdict| verdict.is_none())
            .count()
    }

    pub fn count(&self, answer: Answer) -> usize {
        self.verdicts
            .iter()
            .filter(|verdict| **verdict == Some(Verdict::Answered(answer)))
            .count()
    }

    /// Answer the current song, in place of any earlier answer.
    pub fn answer(&mut self, answer: Answer) {
        if let Some(verdict) = self.verdicts.get_mut(self.position) {
            *verdict = Some(Verdict::Answered(answer));
        }
        self.move_on();
    }

    /// Leave the current song for the next one. An answer it has stays.
    pub fn pass_over(&mut self, reason: Verdict) {
        if let Some(verdict) = self.verdicts.get_mut(self.position) {
            verdict.get_or_insert(reason);
        }
        self.move_on();
    }

    /// Make the current song one still to be asked about.
    pub fn clear(&mut self) {
        if let Some(verdict) = self.verdicts.get_mut(self.position) {
            *verdict = None;
        }
    }

    /// Returns whether another song became the current one.
    pub fn go_to(&mut self, song: TrackId) -> bool {
        let nth = self
            .songs
            .iter()
            .position(|listed| listed.track.id() == song);
        self.go_to_position(nth)
    }

    pub fn go_to_previous(&mut self) -> bool {
        self.go_to_position((0..self.position).rev().find(|nth| self.is_playable(*nth)))
    }

    pub fn go_to_next(&mut self) -> bool {
        self.go_to_position(
            (self.position + 1..self.songs.len()).find(|nth| self.is_playable(*nth)),
        )
    }

    fn go_to_position(&mut self, nth: Option<usize>) -> bool {
        let Some(nth) = nth.filter(|nth| *nth != self.position) else {
            return false;
        };
        self.position = nth;
        true
    }

    fn is_playable(&self, nth: usize) -> bool {
        self.verdicts[nth] != Some(Verdict::Unplayable)
    }

    fn move_on(&mut self) {
        let next = self.unasked_from_here().next();
        self.position = next.unwrap_or(self.songs.len());
    }

    /// Songs after the current one come first, then those left behind.
    fn unasked_from_here(&self) -> impl Iterator<Item = usize> {
        let after = self.position + 1..self.songs.len();
        after
            .chain(0..self.position)
            .filter(|nth| self.verdicts[*nth].is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::test_tracks::listed;

    fn run_of(songs: i64) -> TeachRun {
        let mut run = TeachRun::awaiting(RequestId(1), "STILL".into());
        run.receive((1..=songs).map(|id| listed(id, &[])).collect());
        run
    }

    fn current(run: &TeachRun) -> Option<i64> {
        run.current().map(|song| song.track.id().0)
    }

    #[test]
    fn answering_makes_the_next_song_current() {
        let mut run = run_of(2);

        run.answer(Answer::Yes);

        assert_eq!(current(&run), Some(2));
        assert_eq!(run.songs_left(), 1);
    }

    #[test]
    fn changing_an_answer_goes_on_to_the_next_song_without_one() {
        let mut run = run_of(4);
        run.answer(Answer::Yes);
        run.answer(Answer::Yes);
        run.go_to(TrackId(1));

        run.answer(Answer::No);

        assert_eq!(current(&run), Some(3));
        assert_eq!((run.count(Answer::Yes), run.count(Answer::No)), (1, 1));
    }

    #[test]
    fn songs_keep_their_order_when_one_is_gone_back_to_and_answered() {
        let mut run = run_of(3);
        run.answer(Answer::Yes);
        run.answer(Answer::Yes);
        run.go_to(TrackId(1));

        run.answer(Answer::No);

        let listed: Vec<_> = run
            .songs()
            .map(|(song, verdict)| (song.track.id().0, verdict))
            .collect();
        let [yes, no] = [Answer::Yes, Answer::No].map(|answer| Some(Verdict::Answered(answer)));
        assert_eq!(listed, [(1, no), (2, yes), (3, None)]);
    }

    #[test]
    fn a_song_left_behind_comes_up_before_the_run_ends() {
        let mut run = run_of(2);
        run.go_to_next();

        run.answer(Answer::Yes);

        assert_eq!(current(&run), Some(1));
    }

    #[test]
    fn a_skipped_song_does_not_come_up_again() {
        let mut run = run_of(2);
        run.pass_over(Verdict::Skipped);

        run.answer(Answer::Yes);

        assert_eq!(current(&run), None);
    }

    #[test]
    fn skipping_a_song_gone_back_to_keeps_its_answer() {
        let mut run = run_of(2);
        run.answer(Answer::Yes);
        run.go_to_previous();

        run.pass_over(Verdict::Skipped);

        assert_eq!(current(&run), Some(2));
        assert_eq!(run.count(Answer::Yes), 1);
    }

    #[test]
    fn a_cleared_song_is_asked_about_again() {
        let mut run = run_of(2);
        run.answer(Answer::Yes);
        run.go_to_previous();
        run.clear();
        run.go_to_next();

        run.answer(Answer::No);

        assert_eq!(current(&run), Some(1));
        assert_eq!(run.count(Answer::Yes), 0);
    }

    #[test]
    fn going_back_passes_a_song_that_could_not_be_played() {
        let mut run = run_of(3);
        run.answer(Answer::No);
        run.pass_over(Verdict::Unplayable);

        run.go_to_previous();

        assert_eq!(current(&run), Some(1));
    }

    #[test]
    fn the_last_song_can_be_gone_back_to_once_the_run_is_over() {
        let mut run = run_of(1);
        run.answer(Answer::Yes);

        assert!(run.go_to_previous());

        assert_eq!(current(&run), Some(1));
    }

    #[test]
    fn the_totals_count_each_answer_and_leave_out_skips() {
        let mut run = run_of(4);
        run.answer(Answer::Yes);
        run.pass_over(Verdict::Skipped);
        run.answer(Answer::Yes);

        assert_eq!(run.count(Answer::Yes), 2);
        assert_eq!(run.count(Answer::No), 0);
    }
}

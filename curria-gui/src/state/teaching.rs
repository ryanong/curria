//! Answering a short run of songs for one tag: what each answer saves, and
//! which song plays.

use curria::Suggestions;
use curria::catalog::{AudioSource, TrackId};

use super::{Answer, LibraryState, SongOrder, TeachAction, TeachRun, Verdict, position_of_click};
use crate::playback::PlaybackEvent;
use crate::workers::{PlaybackCommand, QueryCommand, RequestId};

/// Where in a song to start playing it for an answer: past the intro.
const PAST_INTRO: f32 = 1.0 / 3.0;
pub(super) const JUMP_SECS: f64 = 10.0;
/// A jump forward stops this far from the end, so there is something to hear.
const LAST_SECS: f64 = 1.0;

impl LibraryState {
    /// Ask about a short run of songs for one tag. The area the user came
    /// from stays open underneath.
    pub fn teach(&mut self, tag: String) {
        let request = self.take_request_id();
        self.teaching = Some(TeachRun::awaiting(request, tag.clone()));
        self.queries.send(QueryCommand::Suggest {
            request,
            label: tag,
        });
    }

    /// Ask about the tag's own songs, least sure first, as its screen lists them.
    pub fn teach_least_sure(&mut self, tag: String) {
        let songs: Vec<_> = super::tag_songs::tag_songs(&tag, self.tracks.all())
            .into_iter()
            .take(super::SONGS_PER_RUN)
            .collect();
        let mut run = TeachRun::awaiting(self.take_request_id(), tag);
        run.receive(songs);
        self.teaching = Some(run);
        self.play_taught_song();
    }

    pub fn finish_teaching(&mut self) {
        self.teaching = None;
    }

    pub fn do_while_teaching(&mut self, action: TeachAction) {
        match action {
            TeachAction::Answer(answer) => self.answer_taught_song(answer),
            TeachAction::Skip => self.pass_over_taught_song(Verdict::Skipped),
            TeachAction::ClearAnswer => self.clear_taught_answer(),
            TeachAction::PreviousSong => self.change_taught_song(TeachRun::go_to_previous),
            TeachAction::NextSong => self.change_taught_song(TeachRun::go_to_next),
        }
    }

    /// The run's songs, in its order.
    pub fn taught_songs(&self) -> SongOrder {
        self.teaching
            .iter()
            .flat_map(TeachRun::songs)
            .map(|(song, _)| song.track.id())
            .collect()
    }

    fn taught_song(&self) -> Option<AudioSource> {
        Some(self.teaching.as_ref()?.current()?.track.source.clone())
    }

    pub(super) fn songs_to_teach(&mut self, request: RequestId, suggestions: Suggestions) {
        let Some(run) = self.teaching.as_mut().filter(|run| run.owns(request)) else {
            return;
        };
        let songs = suggestions
            .candidates
            .iter()
            .filter_map(|(id, _)| self.tracks.find(*id).cloned())
            .collect();
        run.receive(songs);
        self.play_taught_song();
    }

    /// Ask about another song of the run, answered or not.
    pub fn teach_song(&mut self, song: TrackId) {
        self.change_taught_song(|run| run.go_to(song));
    }

    fn change_taught_song(&mut self, go: impl FnOnce(&mut TeachRun) -> bool) {
        if self.teaching.as_mut().is_some_and(go) {
            self.play_taught_song();
        }
    }

    fn answer_taught_song(&mut self, answer: Answer) {
        let Some(source) = self.taught_song() else {
            return;
        };
        self.withdraw_taught_answer();
        let Some(run) = self.teaching.as_mut() else {
            return;
        };
        let tag = run.tag().to_string();
        run.answer(answer);
        self.send_label(source.path, tag, Some(answer.fit()));
        self.play_taught_song();
    }

    fn pass_over_taught_song(&mut self, reason: Verdict) {
        let Some(run) = self.teaching.as_mut().filter(|run| run.current().is_some()) else {
            return;
        };
        run.pass_over(reason);
        self.play_taught_song();
    }

    fn clear_taught_answer(&mut self) {
        self.withdraw_taught_answer();
        if let Some(run) = &mut self.teaching {
            run.clear();
        }
    }

    /// Put the song's rating back as it was before the run. Changing an answer
    /// does this too: withdrawing only reaches one rating back.
    fn withdraw_taught_answer(&mut self) {
        let (Some(source), Some(run)) = (self.taught_song(), &self.teaching) else {
            return;
        };
        if let Some(Verdict::Answered(_)) = run.current_verdict() {
            let label = run.tag().to_string();
            let request = self.take_request_id();
            self.queries.send(QueryCommand::UndoRating {
                request,
                track: source.id,
                label,
            });
        }
    }

    /// Play the song being asked about, or nothing once the run is over.
    fn play_taught_song(&mut self) {
        match self.taught_song() {
            Some(source) => self.play_past_intro(source, self.taught_songs()),
            None => self.playback.send(PlaybackCommand::Pause),
        }
    }

    pub(super) fn play_past_intro(&mut self, source: AudioSource, list: SongOrder) {
        let from_secs = source
            .duration_secs
            .map_or(0.0, |duration| position_of_click(duration, PAST_INTRO));
        self.play_from(source, from_secs, list);
    }

    pub(super) fn play_or_pause_taught_song(&mut self) {
        let Some(source) = self.taught_song() else {
            return;
        };
        if self.player.has_loaded(source.id) {
            self.toggle_playback();
        } else {
            self.play_taught_song();
        }
    }

    pub(super) fn jump_in_taught_song(&mut self, by_secs: f64) {
        if let Some(source) = self.taught_song() {
            self.jump_in(source, by_secs);
        }
    }

    /// Jump in a song, if it is the one that is loaded.
    pub(super) fn jump_in(&mut self, source: AudioSource, by_secs: f64) {
        let Some(loaded) = self
            .player
            .loaded()
            .filter(|loaded| loaded.track == source.id)
        else {
            return;
        };
        let secs = loaded.position_after(by_secs, LAST_SECS);
        if loaded.ended {
            self.play_from(source, secs, self.followed_list());
        } else {
            self.playback.send(PlaybackCommand::Seek { secs });
        }
    }

    pub(super) fn teaching_cannot_open(&self, event: &PlaybackEvent) -> bool {
        let PlaybackEvent::CouldNotPlay { path, .. } = event else {
            return false;
        };
        self.player.is_opening(path)
            && self
                .taught_song()
                .is_some_and(|source| source.path == *path)
    }

    pub(super) fn pass_over_unplayable_song(&mut self) {
        let title = self
            .teaching
            .as_ref()
            .and_then(TeachRun::current)
            .map(|song| song.track.display_title().to_string());
        self.inform(format!(
            "Skipped '{}': its file cannot be played",
            title.unwrap_or_default()
        ));
        self.pass_over_taught_song(Verdict::Unplayable);
    }
}

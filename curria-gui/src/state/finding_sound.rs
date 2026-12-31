//! Describing a sound, moving the line among its songs, and keeping it: as a
//! new sound tag, or as the new line of a saved one. Nothing is tagged before
//! the line is kept.

use curria::{FoundSound, SuggestedSounds};

use super::import_review::ReviewStep;
use super::{Area, LibraryState, LineChange, SoundLine, TagTab, songs};
use crate::workers::{QueryCommand, RequestId, SoundChange};

const NONE_HEARD: &str = "Sounds can be found once curria has listened to your songs.";
const UNREADABLE: &str = "Curria cannot read those words. Describe the sound in English.";

#[derive(Default)]
pub struct SoundFinder {
    suggestions_request: Option<RequestId>,
    suggestions: Option<SuggestedSounds>,
    /// Where the sound is described or adjusted. Anywhere else it is given up.
    area: Option<Area>,
    songs_request: Option<RequestId>,
    line: Option<SoundLine>,
    problem: Option<String>,
    keeping: Option<RequestId>,
}

impl SoundFinder {
    /// Give up what is being described. The suggestions stay.
    fn start_over(&mut self) {
        *self = Self {
            suggestions_request: self.suggestions_request,
            suggestions: self.suggestions.take(),
            ..Self::default()
        };
    }

    fn awaiting_songs(&mut self, request: RequestId, area: Area) {
        self.start_over();
        self.songs_request = Some(request);
        self.area = Some(area);
    }

    fn receive_suggestions(&mut self, request: RequestId, suggested: SuggestedSounds) {
        if self.suggestions_request == Some(request) {
            self.suggestions = Some(suggested);
        }
    }

    /// Returns whether this is the answer to the latest question.
    fn receives(&mut self, request: RequestId) -> bool {
        let is_latest = self.songs_request == Some(request);
        if is_latest {
            self.songs_request = None;
        }
        is_latest
    }

    /// The failure itself is shown as a message.
    pub(super) fn failed(&mut self, request: RequestId) {
        self.receives(request);
        if self.keeping == Some(request) {
            self.keeping = None;
        }
    }
}

impl LibraryState {
    // ── Reading ─────────────────────────────────────────────────────────

    /// The sounds to start from, once their closest songs are known.
    pub fn suggested_sounds(&self) -> Option<&SuggestedSounds> {
        self.sound_finder.suggestions.as_ref()
    }

    /// Why the described sound has no songs to show.
    pub fn sound_problem(&self) -> Option<&str> {
        self.sound_finder_here()?.problem.as_deref()
    }

    /// What the page says instead of suggestions when there is no song to
    /// compare a sound with.
    pub fn why_no_sounds(&self) -> Option<&'static str> {
        let suggested = self.suggested_sounds()?;
        (suggested.songs_heard == 0).then_some(NONE_HEARD)
    }

    pub fn is_finding_sound(&self) -> bool {
        self.sound_finder_here()
            .is_some_and(|finder| finder.songs_request.is_some())
    }

    /// The songs beside the open sound while its line can be moved.
    pub fn sound_line(&self) -> Option<&SoundLine> {
        self.sound_finder_here()?.line.as_ref()
    }

    /// Whether the line belongs to a saved sound tag.
    pub fn is_adjusting_sound(&self) -> bool {
        self.sound_line().is_some() && matches!(self.navigation.current(), Area::SoundTag(_))
    }

    /// Whether the line has a way back other than leaving the page.
    pub fn can_cancel_sound_line(&self) -> bool {
        self.is_adjusting_sound() || self.navigation.is_open(&Area::ImportReview)
    }

    pub fn is_keeping_sound_line(&self) -> bool {
        self.sound_finder.keeping.is_some()
    }

    /// What moving the line does, under the sound's name.
    pub fn sound_line_words(&self) -> String {
        let Some(line) = self.sound_line() else {
            return String::new();
        };
        if !self.is_adjusting_sound() {
            return "Drag the line to the last song that fits. Nothing is tagged yet.".into();
        }
        match line.change() {
            LineChange::Unmoved => "Drag the line to the last song that fits.".into(),
            LineChange::SameSongs => "The line has moved, with as many songs as before.".into(),
            LineChange::Adds(count) => format!("{} would be added.", songs(count)),
            LineChange::Loses(count) => format!("{} would lose this tag.", songs(count)),
        }
    }

    /// "Tag 12 songs", or "Keep 14 songs" for a saved sound tag.
    pub fn keep_sound_line_words(&self) -> String {
        let count = self.sound_line().map_or(0, SoundLine::songs_with_sound);
        let verb = if self.is_adjusting_sound() {
            "Keep"
        } else {
            "Tag"
        };
        format!("{verb} {}", songs(count))
    }

    fn sound_finder_here(&self) -> Option<&SoundFinder> {
        let area = self.navigation.current();
        Some(&self.sound_finder).filter(|finder| finder.area.as_ref() == Some(area))
    }

    // ── Finding ─────────────────────────────────────────────────────────

    /// List songs from most to least like `phrase`.
    pub fn find_sound(&mut self, phrase: &str) {
        if phrase.trim().is_empty() {
            return;
        }
        let request = self.take_request_id();
        self.sound_finder
            .awaiting_songs(request, self.navigation.current().clone());
        self.queries.send(QueryCommand::FindSound {
            request,
            phrase: phrase.trim().to_string(),
        });
    }

    /// Show the open sound tag's line, starting where it stands.
    pub fn adjust_sound(&mut self) {
        let Area::SoundTag(term) = self.navigation.current().clone() else {
            return;
        };
        self.open_tag_tab(TagTab::Songs);
        let request = self.take_request_id();
        self.sound_finder
            .awaiting_songs(request, Area::SoundTag(term.clone()));
        self.queries
            .send(QueryCommand::AdjustSound { request, term });
    }

    /// The words are being changed, so what was wrong with them is not news.
    pub fn sound_retyped(&mut self) {
        self.sound_finder.problem = None;
    }

    pub fn leave_sound_line(&mut self) {
        self.sound_finder.start_over();
    }

    /// Ask for the suggestions again while a page shows them.
    pub(super) fn suggest_sounds_if_shown(&mut self) {
        let is_shown = match self.navigation.current() {
            Area::Sounds => true,
            Area::ImportReview => self.is_picking_sounds_to_import(),
            _ => false,
        };
        if is_shown {
            let request = self.take_request_id();
            self.sound_finder.suggestions_request = Some(request);
            self.queries.send(QueryCommand::SuggestSounds { request });
        }
    }

    pub(super) fn is_picking_sounds_to_import(&self) -> bool {
        self.import_review
            .as_ref()
            .is_some_and(|review| review.step() == ReviewStep::Sounds)
    }

    // ── The line ────────────────────────────────────────────────────────

    /// Put the line below the nth song, counted from 1.
    pub fn move_sound_line_below(&mut self, nth: usize) {
        self.move_sound_line(|line| line.move_below(nth));
    }

    /// Put one more song above the line, or one fewer.
    pub fn move_sound_line_by_one(&mut self, down: bool) {
        self.move_sound_line(if down {
            SoundLine::move_down
        } else {
            SoundLine::move_up
        });
    }

    fn move_sound_line(&mut self, move_it: impl FnOnce(&mut SoundLine)) {
        if let Some(line) = &mut self.sound_finder.line
            && self.sound_finder.keeping.is_none()
        {
            move_it(line);
        }
    }

    /// Tag the songs above the line, or keep a saved sound tag's new line.
    pub fn keep_sound_line(&mut self) {
        let Some(line) = self.sound_line() else {
            return;
        };
        if self.is_keeping_sound_line() {
            return;
        }
        let (phrase, threshold) = (line.phrase().to_string(), line.threshold());
        let change = if self.is_adjusting_sound() {
            SoundChange::MoveLine {
                term: phrase,
                threshold,
            }
        } else {
            SoundChange::Save { phrase, threshold }
        };
        let request = self.take_request_id();
        self.sound_finder.keeping = Some(request);
        self.queries
            .send(QueryCommand::ChangeSound { request, change });
    }

    // ── Events ──────────────────────────────────────────────────────────

    pub(super) fn sounds_suggested(&mut self, request: RequestId, suggested: SuggestedSounds) {
        self.sound_finder.receive_suggestions(request, suggested);
    }

    pub(super) fn sound_found(&mut self, request: RequestId, found: FoundSound) {
        if !self.sound_finder.receives(request) {
            return;
        }
        match found {
            FoundSound::Songs(songs) => self.sound_finder.line = Some(SoundLine::new(songs)),
            FoundSound::Saved(term) => self.open_sound_described_again(term),
            FoundSound::Unusable(reason) => self.sound_problem_is(reason.to_string()),
            FoundSound::UnreadableWords => self.sound_problem_is(UNREADABLE.into()),
            FoundSound::NoneHeard => self.sound_problem_is(NONE_HEARD.into()),
        }
    }

    /// Opening the tag would lose the import's choices, so there it is only
    /// said to exist.
    fn open_sound_described_again(&mut self, term: String) {
        match self.navigation.current() {
            Area::Sounds => self.open_area(Area::SoundTag(term)),
            _ => self.sound_problem_is(format!("You already have the sound tag \"{term}\".")),
        }
    }

    fn sound_problem_is(&mut self, problem: String) {
        self.sound_finder.problem = Some(problem);
    }

    /// Open the songs of the sound tag just made. The import goes on to the
    /// next sound instead.
    pub(super) fn sound_line_kept(&mut self, request: RequestId) {
        if self.sound_finder.keeping != Some(request) {
            return;
        }
        let made = self.sound_line().map(|line| line.phrase().to_string());
        self.sound_finder.start_over();
        if let Some(term) = made.filter(|_| self.navigation.is_open(&Area::Sounds)) {
            self.open_area(Area::SoundTag(term));
        }
    }
}

#[cfg(test)]
#[path = "finding_sound_tests.rs"]
mod tests;

//! The journey beside the library: the one being edited, and where a song or
//! section being dragged would land.

use anyhow::Result;
use curria::catalog::TrackId;
use curria::journeys::{Direction, EditedJourney, Journey, JourneyEntry, JourneyId, KeyFit, Place};

use super::next_songs::Comparison;
use super::{JourneyView, LibraryState, Notice, TrackRow, describe};
use crate::track_column::{Sorting, TrackColumn};
use crate::workers::{QueryCommand, RequestId};

/// What a journey the user starts is called until they rename it.
const NEW_JOURNEY: &str = "New journey";

/// Where a drag would land if let go now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    Song(Place),
    /// Before the section now at this index, or at the end.
    Section(usize),
}

#[derive(Default)]
pub struct JourneyPanel {
    request: Option<RequestId>,
    edited: Option<EditedJourney>,
    landing: Option<Landing>,
    /// How the journey was last sorted, so sorting again turns it round.
    sorted: Option<Sorting>,
    /// Every journey, to choose one from.
    entries: Vec<JourneyEntry>,
    menu_open: bool,
    /// Which way from the selected song the library is narrowed, if any.
    direction: Option<Direction>,
    /// The journey takes most of the window, and the library a narrow list.
    expanded: bool,
    /// The library has the window to itself.
    hidden: bool,
    /// The song the keyboard acts on. It follows the song wherever it moves.
    selected: Option<TrackId>,
}

impl JourneyPanel {
    pub fn journey(&self) -> Option<&Journey> {
        self.edited.as_ref().map(EditedJourney::journey)
    }

    pub fn landing(&self) -> Option<Landing> {
        self.landing
    }

    pub fn entries(&self) -> &[JourneyEntry] {
        &self.entries
    }

    pub fn is_menu_open(&self) -> bool {
        self.menu_open
    }

    pub fn direction(&self) -> Option<Direction> {
        self.direction
    }

    pub fn is_expanded(&self) -> bool {
        self.expanded && !self.hidden
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn selected(&self) -> Option<TrackId> {
        self.selected
    }

    fn select(&mut self, song: TrackId) {
        if self.journey().is_some_and(|journey| journey.contains(song)) {
            self.selected = Some(song);
        }
    }

    /// Select the song before or after the selected one, or the first.
    fn select_beside(&mut self, later: bool) {
        let Some(journey) = self.journey() else {
            return;
        };
        let beside = match self.selected {
            Some(song) => journey.song_beside(song, later),
            None => journey.songs().next(),
        };
        if let Some(song) = beside {
            self.selected = Some(song);
        }
    }

    /// Take out the selected song, selecting the one after it, or else before.
    fn remove_selected(&mut self) -> Result<Option<Journey>> {
        let Some(song) = self.selected else {
            return Ok(None);
        };
        let journey = self.journey().expect("a selected song is in a journey");
        let next = journey
            .song_beside(song, true)
            .or_else(|| journey.song_beside(song, false));
        let saved = self.edit(|journey| {
            journey.remove(song);
            Ok(())
        })?;
        self.selected = next;
        Ok(saved)
    }

    /// Where an added song goes: after the selected song, or else at the end.
    fn place_for_added(&self, journey: &Journey) -> Place {
        let after_selected = self.selected.and_then(|song| journey.place_of(song));
        match after_selected {
            Some(place) => Place::new(place.section, place.index + 1),
            None => {
                let last = journey.sections().len() - 1;
                Place::new(last, journey.sections()[last].songs.len())
            }
        }
    }

    /// Add a library song after the selected one, and select it.
    fn add(&mut self, song: TrackId) -> Result<Option<Journey>> {
        let Some(journey) = self.journey() else {
            return Ok(None);
        };
        if journey.contains(song) {
            return Ok(None);
        }
        let place = self.place_for_added(journey);
        let saved = self.edit(|journey| journey.place(song, place))?;
        self.selected = Some(song);
        Ok(saved)
    }

    pub fn sorted(&self) -> Option<Sorting> {
        self.sorted
    }

    /// Sort by `column`, or the other way round when it is already sorted so.
    fn sorting_by(&self, column: TrackColumn) -> Sorting {
        match self.sorted {
            Some(sorting) if sorting.column == column => Sorting {
                column,
                descending: !sorting.descending,
            },
            _ => Sorting {
                column,
                descending: false,
            },
        }
    }

    pub fn can_undo(&self) -> bool {
        self.edited.as_ref().is_some_and(EditedJourney::can_undo)
    }

    #[cfg(test)]
    pub(super) fn awaiting_for_test(&mut self, request: RequestId) {
        self.awaiting(request);
    }

    fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    /// Open another journey: nothing of the last one's selection, sorting or
    /// undo carries over.
    fn receive(&mut self, request: RequestId, entries: Vec<JourneyEntry>, journey: Journey) {
        if self.request != Some(request) {
            return;
        }
        self.entries = entries;
        self.edited = Some(EditedJourney::new(journey));
        self.selected = None;
        self.sorted = None;
        self.direction = None;
        self.landing = None;
        self.menu_open = false;
    }

    /// Keep the list's name for the open journey in step with it.
    fn rename_entry(&mut self) {
        let Some(journey) = self.journey() else {
            return;
        };
        let (id, name) = (journey.id, journey.name.clone());
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == id) {
            entry.name = name;
        }
    }

    /// Apply an edit; returns the journey to save when it changed it.
    fn edit(&mut self, change: impl FnOnce(&mut Journey) -> Result<()>) -> Result<Option<Journey>> {
        self.landing = None;
        let Some(edited) = self.edited.as_mut() else {
            return Ok(None);
        };
        let before = edited.journey().clone();
        edited.edit(change)?;
        if edited.journey() == &before {
            edited.undo();
            return Ok(None);
        }
        Ok(Some(edited.journey().clone()))
    }

    fn undo(&mut self) -> Option<Journey> {
        let edited = self.edited.as_mut()?;
        let undone = edited.undo().then(|| edited.journey().clone());
        if let Some(song) = self.selected
            && !edited.journey().contains(song)
        {
            self.selected = None;
        }
        undone
    }
}

impl LibraryState {
    pub fn journey_panel(&self) -> &JourneyPanel {
        &self.journey
    }

    pub fn open_latest_journey(&mut self) {
        let request = self.take_request_id();
        self.journey.awaiting(request);
        self.queries
            .send(QueryCommand::OpenLatestJourney { request });
    }

    pub(super) fn journey_opened(
        &mut self,
        request: RequestId,
        entries: Vec<JourneyEntry>,
        journey: Journey,
    ) {
        self.journey.receive(request, entries, journey);
        self.rebuild_shown();
    }

    pub fn open_or_close_journey_menu(&mut self) {
        self.journey.menu_open = !self.journey.menu_open;
    }

    pub fn open_journey(&mut self, journey: JourneyId) {
        let request = self.take_request_id();
        self.journey.awaiting(request);
        self.queries
            .send(QueryCommand::OpenJourney { request, journey });
    }

    pub fn create_journey(&mut self) {
        let request = self.take_request_id();
        self.journey.awaiting(request);
        self.queries.send(QueryCommand::CreateJourney {
            request,
            name: NEW_JOURNEY.into(),
        });
    }

    /// Delete the open journey, opening the latest one left.
    pub fn delete_journey(&mut self) {
        let Some(journey) = self.journey.journey().map(|journey| journey.id) else {
            return;
        };
        let request = self.take_request_id();
        self.journey.awaiting(request);
        self.queries
            .send(QueryCommand::DeleteJourney { request, journey });
    }

    /// Queue the journey as a new playlist in the home, to approve in Sources.
    pub fn send_journey(&mut self) {
        let Some(journey) = self.journey.journey().cloned() else {
            return;
        };
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::SendJourney { request, journey });
    }

    pub(super) fn journey_sent(&mut self, name: &str) {
        self.notices.push(Notice::Info(format!(
            "{name} is waiting in Sources for you to approve."
        )));
        self.refresh_sources();
    }

    /// "Send to Rekordbox" or "Traktor", or plain "Send" before a home is chosen.
    pub fn send_words(&self) -> String {
        match self.sources.home_name() {
            Some(app @ ("Rekordbox" | "Traktor")) => format!("Send to {app}"),
            Some(_) => "Send to your playlists".into(),
            None => "Send".into(),
        }
    }

    pub fn rename_journey(&mut self, name: &str) {
        self.edit_journey(|journey| journey.rename(name));
        self.journey.rename_entry();
    }

    pub fn rename_section(&mut self, index: usize, name: &str) {
        self.edit_journey(|journey| journey.rename_section(index, name));
    }

    /// Show where a drag would land, or nothing when it would land nowhere.
    pub fn show_landing(&mut self, landing: Option<Landing>) {
        self.journey.landing = landing;
    }

    /// Put a song where the drag shows it landing. A song already in the
    /// journey moves there.
    pub fn drop_song(&mut self, song: TrackId) {
        let Some(Landing::Song(place)) = self.journey.landing else {
            self.journey.landing = None;
            return;
        };
        self.edit_journey(|journey| journey.place(song, place));
    }

    /// Move a section to where the drag shows it landing.
    pub fn drop_section(&mut self, from: usize) {
        let Some(Landing::Section(before)) = self.journey.landing else {
            self.journey.landing = None;
            return;
        };
        let to = if before > from { before - 1 } else { before };
        self.edit_journey(|journey| journey.move_section(from, to));
    }

    pub fn remove_from_journey(&mut self, song: TrackId) {
        self.edit_journey(|journey| {
            journey.remove(song);
            Ok(())
        });
    }

    /// The button on a library row: add the song after the selected one, or
    /// take it out when the journey has it.
    pub fn add_or_remove_song(&mut self, song: TrackId) {
        let has_it = self
            .journey
            .journey()
            .is_some_and(|journey| journey.contains(song));
        if has_it {
            self.remove_from_journey(song);
            return;
        }
        let saved = self.journey.add(song);
        self.saved_or_told(saved);
    }

    /// The journey's selected song, when the journey is in sight.
    pub fn compared_song(&self) -> Option<&curria::ListedTrack> {
        if self.journey.hidden {
            return None;
        }
        self.tracks.find(self.journey.selected?)
    }

    /// Narrow the library to songs going `direction` from the selected song,
    /// or show every song again with `None`.
    pub fn choose_direction(&mut self, direction: Option<Direction>) {
        self.journey.direction = direction;
        self.rebuild_shown();
    }

    pub(super) fn comparison(&self) -> Option<Comparison<'_>> {
        Some(Comparison {
            from: self.compared_song()?,
            direction: self.journey.direction?,
        })
    }

    /// How a library song's key mixes with the selected song's.
    pub fn key_fit(&self, song: &curria::ListedTrack) -> KeyFit {
        let Some(from) = self.compared_song() else {
            return KeyFit::Apart;
        };
        KeyFit::between(from.camelot.as_deref(), song.camelot.as_deref())
    }

    /// "8A same key", "8B blends", or the key alone.
    pub fn key_words(&self, song: TrackId, key: &str) -> String {
        let note = self
            .tracks
            .find(song)
            .map_or("", |song| self.key_fit(song).note());
        format!("{key} {note}").trim().to_string()
    }

    /// What the library says when it lists no song.
    pub fn nothing_listed(&self) -> &'static str {
        match (
            self.search.is_pending(),
            self.search.is_active(),
            self.is_comparing(),
        ) {
            (true, _, _) => "Searching…",
            (false, _, true) => "No song fits. Choose Any to see every song.",
            (false, true, false) => {
                "Nothing like that in this search. Clear the search to look through your whole library."
            }
            (false, false, false) => "Nothing like that in your library yet.",
        }
    }

    pub fn is_comparing(&self) -> bool {
        self.comparison().is_some()
    }

    pub fn expand_or_shrink_journey(&mut self) {
        self.journey.expanded = !self.journey.expanded;
    }

    pub fn show_or_hide_journey(&mut self) {
        self.journey.hidden = !self.journey.hidden;
        self.rebuild_shown();
    }

    /// What the panel draws of the open journey.
    pub fn journey_view(&self) -> Option<JourneyView> {
        let journey = self.journey.journey()?;
        Some(JourneyView::of(journey, &self.tracks))
    }

    /// Sort every section by `column`; songs the library lacks come first.
    pub fn sort_journey(&mut self, column: TrackColumn) {
        let sorting = self.journey.sorting_by(column);
        let tracks = &self.tracks;
        let row = |song| tracks.find(song).map(TrackRow::of);
        let saved = self.journey.edit(|journey| {
            journey.sort_within_sections(|a, b| match (row(a), row(b)) {
                (Some(a), Some(b)) => sorting.compare(&a, &b),
                (a, b) => a.is_some().cmp(&b.is_some()),
            });
            Ok(())
        });
        self.journey.sorted = Some(sorting);
        self.saved_or_told(saved);
    }

    pub fn add_section(&mut self) {
        self.edit_journey(|journey| {
            let end = journey.sections().len();
            journey.add_section("New section", end)
        });
    }

    pub fn remove_section(&mut self, index: usize) {
        self.edit_journey(|journey| journey.remove_section(index));
    }

    pub fn select_journey_song(&mut self, song: TrackId) {
        self.journey.select(song);
        self.rebuild_shown();
    }

    pub fn select_song_beside(&mut self, later: bool) {
        self.journey.select_beside(later);
        self.rebuild_shown();
    }

    /// Move the selected song one place; it stays selected.
    pub fn nudge_selected_song(&mut self, later: bool) {
        let Some(song) = self.journey.selected else {
            return;
        };
        self.edit_journey(|journey| journey.nudge(song, later));
    }

    /// Move the selected song's section one place.
    pub fn nudge_selected_section(&mut self, later: bool) {
        let Some(song) = self.journey.selected else {
            return;
        };
        self.edit_journey(|journey| journey.nudge_section_of(song, later));
    }

    pub fn remove_selected_song(&mut self) {
        let saved = self.journey.remove_selected();
        self.saved_or_told(saved);
    }

    pub fn undo_journey_edit(&mut self) {
        if let Some(journey) = self.journey.undo() {
            self.save_journey(journey);
        }
        self.rebuild_shown();
    }

    fn edit_journey(&mut self, change: impl FnOnce(&mut Journey) -> Result<()>) {
        let saved = self.journey.edit(change);
        self.saved_or_told(saved);
    }

    fn saved_or_told(&mut self, saved: Result<Option<Journey>>) {
        self.rebuild_shown();
        match saved {
            Ok(Some(journey)) => self.save_journey(journey),
            Ok(None) => {}
            Err(error) => self.notices.push(Notice::Error(describe(&error))),
        }
    }

    fn save_journey(&mut self, journey: Journey) {
        let request = self.take_request_id();
        self.queries
            .send(QueryCommand::SaveJourney { request, journey });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel_with(songs: &[i64]) -> JourneyPanel {
        let mut journey = Journey::new(curria::journeys::JourneyId(1), "Friday");
        for (index, &song) in songs.iter().enumerate() {
            journey.place(TrackId(song), Place::new(0, index)).unwrap();
        }
        let mut panel = JourneyPanel::default();
        panel.awaiting(RequestId(1));
        panel.receive(RequestId(1), Vec::new(), journey);
        panel
    }

    #[test]
    fn an_edit_that_changes_nothing_is_not_saved_or_kept_for_undo() {
        let mut panel = panel_with(&[1, 2]);

        let saved = panel
            .edit(|journey| journey.place(TrackId(1), Place::new(0, 0)))
            .unwrap();

        assert!(saved.is_none());
        assert!(!panel.can_undo());
    }

    #[test]
    fn the_selection_follows_a_song_moved_into_the_next_section() {
        let mut panel = panel_with(&[1, 2]);
        panel.select(TrackId(2));

        panel
            .edit(|journey| journey.nudge(TrackId(2), true))
            .unwrap();

        let journey = panel.journey().unwrap();
        assert_eq!(journey.place_of(TrackId(2)), Some(Place::new(1, 0)));
        assert_eq!(panel.selected(), Some(TrackId(2)));
    }

    #[test]
    fn removing_the_selected_song_selects_the_next() {
        let mut panel = panel_with(&[1, 2, 3]);
        panel.select(TrackId(2));

        panel.remove_selected().unwrap();

        assert_eq!(panel.selected(), Some(TrackId(3)));
    }

    #[test]
    fn an_added_song_lands_after_the_selected_one() {
        let mut panel = panel_with(&[1, 2]);
        panel.select(TrackId(1));

        panel.add(TrackId(9)).unwrap();

        let songs: Vec<_> = panel.journey().unwrap().songs().collect();
        assert_eq!(songs, [TrackId(1), TrackId(9), TrackId(2)]);
        assert_eq!(panel.selected(), Some(TrackId(9)));
    }

    #[test]
    fn an_added_song_with_nothing_selected_ends_the_journey() {
        let mut panel = panel_with(&[1]);

        panel.add(TrackId(9)).unwrap();

        let journey = panel.journey().unwrap();
        assert_eq!(journey.place_of(TrackId(9)), Some(Place::new(2, 0)));
    }

    #[test]
    fn sorting_by_the_same_column_again_turns_the_order_round() {
        let mut panel = panel_with(&[1]);
        panel.sorted = Some(panel.sorting_by(TrackColumn::Key));

        let again = panel.sorting_by(TrackColumn::Key);

        assert!(again.descending);
    }

    #[test]
    fn an_edit_clears_where_the_drag_would_land() {
        let mut panel = panel_with(&[1]);
        panel.landing = Some(Landing::Song(Place::new(0, 0)));

        panel
            .edit(|journey| journey.place(TrackId(2), Place::new(0, 0)))
            .unwrap();

        assert_eq!(panel.landing(), None);
    }
}

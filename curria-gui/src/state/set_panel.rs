//! The set beside the library: the one being edited, and where a song or
//! section being dragged would land.

use std::sync::Arc;

use anyhow::Result;
use curria::ListedTrack;
use curria::catalog::TrackId;
use curria::sets::{
    EditedSet, IntensityLevel, KeyFit, Place, RankedSong, Set, SetEntry, SetFolder, SetId,
};

use super::next_songs::{Comparison, Ranking, RankingKey};
use super::row_key::shown_key;
use super::{
    Area, LibraryState, Moment, Notice, RowKey, SetView, SongFilters, SongName, TrackRow, WhatNext,
    describe,
};
use crate::track_column::{Sorting, TrackColumn};
use crate::workers::{QueryCommand, RequestId};

/// What a set the user starts is called until they rename it.
const NEW_SET: &str = "New set";

/// Where a drag would land if let go now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Landing {
    Song(Place),
    /// Before the section now at this index, or at the end.
    Section(usize),
}

#[derive(Default)]
pub struct SetPanel {
    request: Option<RequestId>,
    /// The request whose set is shown on the screen once it opens.
    to_show: Option<RequestId>,
    edited: Option<EditedSet>,
    landing: Option<Landing>,
    /// How the set was last sorted, so sorting again turns it round.
    sorted: Option<Sorting>,
    /// Every set, to choose one from.
    entries: Vec<SetEntry>,
    menu_open: bool,
    /// What the songs listed beside the set are narrowed by.
    filters: SongFilters,
    /// How they are sorted, unless in their usual order.
    listed_sorting: Option<Sorting>,
    /// What the user chose to list beside the set.
    what_next: WhatNext,
    /// The library has the window to itself.
    hidden: bool,
    /// The song the keyboard acts on. It follows the song wherever it moves.
    selected: Option<TrackId>,
    /// The song and how far along it the pointer is on the set's picture.
    pointed: Option<(TrackId, f32)>,
    /// How the library ranked the songs to follow the selected one.
    ranking: Option<Ranking>,
    /// The songs changed since; the ranking stays until a new one arrives.
    ranking_outdated: bool,
    /// The open set asked for again and not yet answered.
    pub(super) reread: Option<RequestId>,
    /// The ranking asked for and not yet answered.
    pub(super) ranking_asked: Option<(RequestId, RankingKey)>,
    /// The catalogue's names for the open set's songs.
    names: Vec<SongName>,
}

impl SetPanel {
    /// Have the songs ranked again, dropping an answer still on its way.
    pub(super) fn ranking_is_outdated(&mut self) {
        self.ranking_outdated = true;
        self.ranking_asked = None;
    }

    pub fn set(&self) -> Option<&Set> {
        self.edited.as_ref().map(EditedSet::set)
    }

    pub fn landing(&self) -> Option<Landing> {
        self.landing
    }

    pub fn entries(&self) -> &[SetEntry] {
        &self.entries
    }

    pub fn is_menu_open(&self) -> bool {
        self.menu_open
    }

    pub(super) fn filters(&self) -> &SongFilters {
        &self.filters
    }

    pub(super) fn filters_mut(&mut self) -> &mut SongFilters {
        &mut self.filters
    }

    pub fn listed_sorting(&self) -> Option<Sorting> {
        self.listed_sorting
    }

    pub(super) fn what_next(&self) -> WhatNext {
        self.what_next
    }

    pub(super) fn choose_what_next(&mut self, what_next: WhatNext) {
        self.what_next = what_next;
    }

    pub fn is_hidden(&self) -> bool {
        self.hidden
    }

    pub fn selected(&self) -> Option<TrackId> {
        self.selected
    }

    fn select(&mut self, song: TrackId) {
        if self.set().is_some_and(|set| set.contains(song)) {
            self.selected = Some(song);
        }
    }

    /// Select the song before or after the selected one, or the first.
    fn select_beside(&mut self, later: bool) {
        let Some(set) = self.set() else {
            return;
        };
        let beside = match self.selected {
            Some(song) => set.song_beside(song, later),
            None => set.songs().next(),
        };
        if let Some(song) = beside {
            self.selected = Some(song);
        }
    }

    /// Take out the selected song, selecting the one after it, or else before.
    fn remove_selected(&mut self) -> Result<Option<Set>> {
        let Some(song) = self.selected else {
            return Ok(None);
        };
        let set = self.set().expect("a selected song is in a set");
        let next = set
            .song_beside(song, true)
            .or_else(|| set.song_beside(song, false));
        let saved = self.edit(|set| {
            set.remove(song);
            Ok(())
        })?;
        self.selected = next;
        Ok(saved)
    }

    /// Where an added song goes: before the selected song when songs to go
    /// there are listed, otherwise after it, or at the end with none selected.
    fn place_for_added(&self, set: &Set) -> Place {
        let selected = self.selected.and_then(|song| set.place_of(song));
        match selected {
            Some(place) if self.what_next == WhatNext::Before => place,
            Some(place) => Place::new(place.section, place.index + 1),
            None => {
                let last = set.sections().len() - 1;
                Place::new(last, set.sections()[last].songs.len())
            }
        }
    }

    /// Add a library song beside the selected one, or at the end, and select
    /// it. Returns the set to save, or `None` when it has the song.
    pub(super) fn add(&mut self, song: TrackId) -> Result<Option<Set>> {
        let Some(set) = self.set() else {
            return Ok(None);
        };
        if set.contains(song) {
            return Ok(None);
        }
        let place = self.place_for_added(set);
        let saved = self.edit(|set| set.place(song, place))?;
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
        self.edited.as_ref().is_some_and(EditedSet::can_undo)
    }

    #[cfg(test)]
    pub(super) fn awaiting_for_test(&mut self, request: RequestId) {
        self.awaiting(request);
    }

    fn awaiting(&mut self, request: RequestId) {
        self.request = Some(request);
    }

    /// Every set as the library has it, but for the open one, which may have
    /// been edited since.
    pub(super) fn receive_entries(&mut self, entries: Vec<SetEntry>) {
        self.entries = entries;
        self.keep_entry_in_step();
    }

    /// Open another set: nothing of the last one's selection, sorting or
    /// undo carries over.
    fn receive(
        &mut self,
        request: RequestId,
        entries: Vec<SetEntry>,
        set: Set,
        names: Vec<SongName>,
    ) {
        if self.request != Some(request) {
            return;
        }
        self.entries = entries;
        self.names = names;
        self.edited = Some(EditedSet::new(set));
        self.selected = None;
        self.sorted = None;
        self.filters = SongFilters::default();
        self.listed_sorting = None;
        self.what_next = self.what_next.in_another_set();
        self.landing = None;
        self.menu_open = false;
    }

    /// Take the open set as the library has it now. The selection and undo
    /// stay when the set is the same; undo could otherwise bring back songs
    /// the library no longer has.
    fn receive_reread(&mut self, entries: Vec<SetEntry>, set: Set, names: Vec<SongName>) {
        self.reread = None;
        self.entries = entries;
        if !self.is_open(set.id) {
            return;
        }
        self.names = names;
        if self.set() != Some(&set) {
            self.edited = Some(EditedSet::new(set));
            self.landing = None;
            self.drop_selection_if_gone();
        }
    }

    /// Keep the list's name and songs for the open set in step with it. Its
    /// length follows once the library has saved it.
    fn keep_entry_in_step(&mut self) {
        let Some(set) = self.edited.as_ref().map(EditedSet::set) else {
            return;
        };
        if let Some(entry) = self.entries.iter_mut().find(|entry| entry.id == set.id) {
            entry.name = set.name.clone();
            entry.songs = set.songs().collect();
            entry.song_count = entry.songs.len();
        }
    }

    pub(super) fn name_of(&self, set: SetId) -> Option<&str> {
        let entry = self.entries.iter().find(|entry| entry.id == set)?;
        Some(&entry.name)
    }

    /// The catalogue's name for a song of the open set, also one no longer
    /// in the library.
    pub(super) fn title_of(&self, song: TrackId) -> Option<&str> {
        let name = self.names.iter().find(|name| name.id == song)?;
        Some(&name.title)
    }

    pub(super) fn artist_of(&self, song: TrackId) -> Option<&str> {
        let name = self.names.iter().find(|name| name.id == song)?;
        Some(&name.artist)
    }

    /// Whether this set is the one being edited here.
    pub(super) fn is_open(&self, set: SetId) -> bool {
        self.set().is_some_and(|open| open.id == set)
    }

    /// Add a song after the last one, leaving the selection. Returns the set
    /// to save, or `None` when it has the song.
    pub(super) fn add_at_end(&mut self, song: TrackId) -> Result<Option<Set>> {
        self.edit(|set| {
            set.add_at_end(song);
            Ok(())
        })
    }

    /// Take a song out unless it was moved since the set was `as_left`.
    /// Returns the set to save, or `None` when the song has moved or gone.
    pub(super) fn take_out_unless_moved(
        &mut self,
        song: TrackId,
        as_left: &Set,
    ) -> Result<Option<Set>> {
        let saved = self.edit(|set| {
            set.remove_unless_moved(song, as_left);
            Ok(())
        });
        self.drop_selection_if_gone();
        saved
    }

    fn drop_selection_if_gone(&mut self) {
        let is_gone = |song: &TrackId| !self.set().is_some_and(|set| set.contains(*song));
        if self.selected.as_ref().is_some_and(is_gone) {
            self.selected = None;
        }
    }

    /// Apply an edit; returns the set to save when it changed it.
    fn edit(&mut self, change: impl FnOnce(&mut Set) -> Result<()>) -> Result<Option<Set>> {
        self.landing = None;
        let Some(edited) = self.edited.as_mut() else {
            return Ok(None);
        };
        let before = edited.set().clone();
        edited.edit(change)?;
        if edited.set() == &before {
            edited.undo();
            return Ok(None);
        }
        Ok(Some(edited.set().clone()))
    }

    fn undo(&mut self) -> Option<Set> {
        let edited = self.edited.as_mut()?;
        let undone = edited.undo().then(|| edited.set().clone());
        self.drop_selection_if_gone();
        undone
    }
}

impl LibraryState {
    pub fn set_panel(&self) -> &SetPanel {
        &self.set
    }

    pub fn open_latest_set(&mut self) {
        let request = self.take_request_id();
        self.set.awaiting(request);
        self.queries.send(QueryCommand::OpenLatestSet { request });
    }

    pub(super) fn set_opened(
        &mut self,
        request: RequestId,
        entries: Vec<SetEntry>,
        folders: Vec<SetFolder>,
        set: Set,
        names: Vec<SongName>,
    ) {
        let opened = set.id;
        self.names.fold_sets(&entries);
        self.folders_read(folders);
        if self.set.reread == Some(request) {
            self.set.receive_reread(entries, set, names);
        } else {
            self.set.receive(request, entries, set, names);
        }
        self.match_names();
        self.rebuild_shown();
        if self.set.to_show == Some(request) {
            self.set.to_show = None;
            self.open_area(Area::Set(opened));
        }
    }

    /// Read the open set again, as an update may have put a returning song in
    /// the place of its new copy.
    pub(super) fn reread_open_set(&mut self) {
        let Some(set) = self.set.set().map(|set| set.id) else {
            return;
        };
        let request = self.take_request_id();
        self.set.reread = Some(request);
        self.queries.send(QueryCommand::OpenSet { request, set });
    }

    /// Ask for a set to open and be shown on the screen.
    fn request_to_show(&mut self) -> RequestId {
        let request = self.take_request_id();
        self.set.awaiting(request);
        self.set.to_show = Some(request);
        request
    }

    pub fn open_or_close_set_menu(&mut self) {
        self.set.menu_open = !self.set.menu_open;
    }

    pub fn open_set(&mut self, set: SetId) {
        let request = self.take_request_id();
        self.set.awaiting(request);
        self.queries.send(QueryCommand::OpenSet { request, set });
    }

    /// Start a set where the user is: in the folder the sidebar shows on its
    /// own, or outside any.
    pub fn create_set(&mut self) {
        let request = self.request_to_show();
        self.queries.send(QueryCommand::CreateSet {
            request,
            name: NEW_SET.into(),
            folder: self.open_folder_id(),
        });
    }

    pub fn duplicate_open_set(&mut self) {
        if let Some(set) = self.set.set().map(|set| set.id) {
            self.duplicate_set(set);
        }
    }

    /// Copy a set, open or not, and open the copy.
    pub fn duplicate_set(&mut self, set: SetId) {
        let request = self.request_to_show();
        self.queries
            .send(QueryCommand::DuplicateSet { request, set });
    }

    /// Delete the open set, opening the latest one left.
    pub fn delete_set(&mut self) {
        let Some(set) = self.set.set().map(|set| set.id) else {
            return;
        };
        let request = self.request_to_show();
        self.queries.send(QueryCommand::DeleteSet { request, set });
    }

    /// Queue the set as a new playlist in the home, to approve in Sources.
    pub fn send_set(&mut self) {
        let Some(set) = self.set.set().cloned() else {
            return;
        };
        let request = self.take_request_id();
        self.queries.send(QueryCommand::SendSet { request, set });
    }

    pub(super) fn set_sent(&mut self, name: &str) {
        self.notices.push(Notice::Info(format!(
            "{name} is waiting in Sources for you to approve."
        )));
        self.refresh_sources();
    }

    /// "Send to Rekordbox" or "Traktor", or plain "Send" before a home is chosen.
    pub fn send_words(&self) -> String {
        match self.sources.home_name() {
            Some(app @ ("Rekordbox" | "Traktor" | "Apple Music")) => format!("Send to {app}"),
            Some(_) => "Send to your playlists".into(),
            None => "Send".into(),
        }
    }

    pub fn rename_set(&mut self, name: &str) {
        self.edit_set(|set| set.rename(name));
    }

    pub fn rename_section(&mut self, index: usize, name: &str) {
        self.edit_set(|set| set.rename_section(index, name));
    }

    /// Show where a drag would land, or nothing when it would land nowhere.
    pub fn show_landing(&mut self, landing: Option<Landing>) {
        self.set.landing = landing;
    }

    /// Put a song where the drag shows it landing. A song already in the
    /// set moves there.
    pub fn drop_song(&mut self, song: TrackId) {
        let Some(Landing::Song(place)) = self.set.landing else {
            self.set.landing = None;
            return;
        };
        self.edit_set(|set| set.place(song, place));
    }

    /// Move a section to where the drag shows it landing.
    pub fn drop_section(&mut self, from: usize) {
        let Some(Landing::Section(before)) = self.set.landing else {
            self.set.landing = None;
            return;
        };
        let to = if before > from { before - 1 } else { before };
        self.edit_set(|set| set.move_section(from, to));
    }

    pub fn remove_from_set(&mut self, song: TrackId) {
        self.edit_set(|set| {
            set.remove(song);
            Ok(())
        });
    }

    /// The button on a library row: add the song beside the selected one, or
    /// take it out when the set has it.
    pub fn add_or_remove_song(&mut self, song: TrackId) {
        let has_it = self.set.set().is_some_and(|set| set.contains(song));
        if has_it {
            self.remove_from_set(song);
            return;
        }
        let saved = self.set.add(song);
        self.select_in_set_only();
        self.saved_or_told(saved);
    }

    /// Sort the songs beside the set by `column`, then the other way round,
    /// then return to their usual order.
    pub fn sort_beside_set(&mut self, column: TrackColumn) {
        self.set.listed_sorting = Sorting::choose(self.set.listed_sorting, column);
        self.rebuild_shown();
    }

    /// Best fit first, or the library's or search's own order.
    pub fn stop_sorting_beside_set(&mut self) {
        self.set.listed_sorting = None;
        self.rebuild_shown();
    }

    pub(super) fn sorted_beside_set(&self, songs: Arc<Vec<ListedTrack>>) -> Arc<Vec<ListedTrack>> {
        let Some(sorting) = self.set.listed_sorting else {
            return songs;
        };
        let mut rows: Vec<_> = songs
            .iter()
            .map(|song| (TrackRow::of(song), song))
            .collect();
        rows.sort_by(|(a, _), (b, _)| sorting.compare(a, b));
        Arc::new(rows.into_iter().map(|(_, song)| song.clone()).collect())
    }

    /// How intense the song the others are compared with is, once measured.
    pub fn compared_level(&self) -> Option<IntensityLevel> {
        let intensity = self.compared_song()?.intensity?;
        Some(IntensityLevel::of(intensity.overall()))
    }

    /// The selected song compared with the library, once the library has
    /// ranked the songs for it or a filter is on.
    pub(super) fn comparison(&self) -> Option<Comparison<'_>> {
        let from = self.compared_song()?;
        let key = self.wanted_ranking()?;
        let ranking = self
            .set
            .ranking
            .as_ref()
            .filter(|ranking| ranking.key == key);
        if ranking.is_none() && !self.has_filters_on() {
            return None;
        }
        let to = key.next.and_then(|next| self.tracks.find(next));
        Some(Comparison { from, to, ranking })
    }

    /// The ranking the selected song and the chosen mode call for.
    fn wanted_ranking(&self) -> Option<RankingKey> {
        let selected = self.compared_song()?.track.id();
        let next = self
            .song_after_selected()
            .filter(|_| self.what_next() == WhatNext::Between)
            .map(|next| next.track.id());
        let mode = self.what_next().ranking_mode()?;
        Some(RankingKey {
            selected,
            mode,
            next,
        })
    }

    /// Ask the library to rank, unless it has or is already asked to.
    pub(super) fn ask_for_ranking(&mut self) {
        let Some(key) = self.wanted_ranking() else {
            return;
        };
        let has = self
            .set
            .ranking
            .as_ref()
            .is_some_and(|ranking| ranking.key == key && !self.set.ranking_outdated);
        let asked = self
            .set
            .ranking_asked
            .is_some_and(|(_, asked)| asked == key);
        if has || asked {
            return;
        }
        let Some(set) = self.set.set().cloned() else {
            return;
        };
        let request = self.take_request_id();
        self.set.ranking_asked = Some((request, key));
        self.queries
            .send(QueryCommand::RankNextSongs { request, set, key });
    }

    pub(super) fn next_songs_ranked(
        &mut self,
        request: RequestId,
        key: RankingKey,
        ranked: Vec<RankedSong>,
    ) {
        if self
            .set
            .ranking_asked
            .is_none_or(|(asked, _)| asked != request)
        {
            return;
        }
        self.set.ranking_asked = None;
        self.set.ranking = Some(Ranking::new(key, &ranked));
        self.set.ranking_outdated = false;
        self.rebuild_shown();
    }

    /// Note where the pointer is on the set's picture, or that it left.
    pub fn point_at_set(&mut self, pointed: Option<(TrackId, f32)>) {
        self.set.pointed = pointed;
    }

    /// The song under the pointer on the set's picture, and the time either side.
    pub fn pointed_moment(&self) -> Option<Moment> {
        let (song, fraction) = self.set.pointed?;
        self.set_view()?.moment(song, f64::from(fraction))
    }

    /// Where the loaded song is in the open set, and the time either side.
    pub fn playing_moment(&self) -> Option<Moment> {
        let song = self.player().loaded()?.track;
        let played = self.player().playhead(song)?;
        self.set_view()?.moment(song, f64::from(played))
    }

    /// The fit of a song beside the set, once the library has ranked it.
    pub fn suggestion_fit(&self, song: TrackId) -> Option<u8> {
        let ranking = self.set.ranking.as_ref()?;
        (Some(ranking.key) == self.wanted_ranking()).then(|| ranking.fit(song))?
    }

    /// How a library song's key mixes with the selected song's.
    pub fn key_fit(&self, song: &ListedTrack) -> KeyFit {
        if let Some(comparison) = self.comparison() {
            return comparison.key_fit(song);
        }
        let Some(from) = self.compared_song() else {
            return KeyFit::Apart;
        };
        KeyFit::between(shown_key(from), shown_key(song))
    }

    /// A song's key as the lists show it: one line for each notation chosen.
    pub fn key_lines(&self, key: Option<&RowKey>) -> Vec<String> {
        key.map(|key| key.lines(self.key_notation()))
            .unwrap_or_default()
    }

    /// "8A same key", "8A Am blends", or the key alone.
    pub fn key_words(&self, song: TrackId, key: Option<&RowKey>) -> String {
        let key = key
            .map(|key| key.words(self.key_notation()))
            .unwrap_or_default();
        let note = self
            .tracks
            .find(song)
            .map_or("", |song| self.key_fit(song).note());
        format!("{key} {note}").trim().to_string()
    }

    /// The song's key is the compared song's, or blends with it.
    pub fn key_blends(&self, song: TrackId) -> bool {
        self.tracks
            .find(song)
            .is_some_and(|song| self.key_fit(song) != KeyFit::Apart)
    }

    /// What the library says when it lists no song.
    pub fn nothing_listed(&self) -> &'static str {
        if let Some(words) = self.nothing_in_open_tag() {
            return words;
        }
        if self.filters_hide_every_song() {
            return "No song passes the filters.";
        }
        match (
            self.search.is_pending(),
            self.search.is_active(),
            self.is_comparing(),
        ) {
            (true, _, _) => "Searching…",
            (false, _, true) => "No song fits.",
            (false, true, false) => {
                "Nothing like that in this search. Clear the search to look through your whole library."
            }
            (false, false, false) => "Nothing like that in your library yet.",
        }
    }

    pub fn is_comparing(&self) -> bool {
        self.comparison().is_some()
    }

    pub fn show_or_hide_set(&mut self) {
        self.set.hidden = !self.set.hidden;
        self.rebuild_shown();
    }

    /// What the panel draws of the open set.
    pub fn set_view(&self) -> Option<SetView> {
        let set = self.set.set()?;
        Some(SetView::of(set, &self.tracks).named(&self.set.names))
    }

    /// Sort every section by `column`; songs the library lacks come first.
    pub fn sort_set(&mut self, column: TrackColumn) {
        let sorting = self.set.sorting_by(column);
        let tracks = &self.tracks;
        let row = |song| tracks.find(song).map(TrackRow::of);
        let saved = self.set.edit(|set| {
            set.sort_within_sections(|a, b| match (row(a), row(b)) {
                (Some(a), Some(b)) => sorting.compare(&a, &b),
                (a, b) => a.is_some().cmp(&b.is_some()),
            });
            Ok(())
        });
        self.set.sorted = Some(sorting);
        self.saved_or_told(saved);
    }

    pub fn add_section(&mut self) {
        self.edit_set(|set| {
            let end = set.sections().len();
            set.add_section("New section", end)
        });
    }

    pub fn remove_section(&mut self, index: usize) {
        self.edit_set(|set| set.remove_section(index));
    }

    pub fn select_set_song(&mut self, song: TrackId) {
        self.set.select(song);
        self.select_in_set_only();
        self.rebuild_shown();
    }

    /// A song selected beside the open set gives way to the set's own, so
    /// only the one chosen latest is acted on.
    pub(super) fn select_in_set_only(&mut self) {
        if matches!(self.navigation.current(), Area::Set(_)) {
            self.navigation.deselect();
        }
    }

    pub fn select_song_beside(&mut self, later: bool) {
        self.set.select_beside(later);
        self.select_in_set_only();
        self.rebuild_shown();
    }

    /// Move the selected song one place; it stays selected.
    pub fn nudge_selected_song(&mut self, later: bool) {
        let Some(song) = self.set.selected else {
            return;
        };
        self.edit_set(|set| set.nudge(song, later));
    }

    /// Move the selected song's section one place.
    pub fn nudge_selected_section(&mut self, later: bool) {
        let Some(song) = self.set.selected else {
            return;
        };
        self.edit_set(|set| set.nudge_section_of(song, later));
    }

    pub fn remove_selected_song(&mut self) {
        let saved = self.set.remove_selected();
        self.select_in_set_only();
        self.saved_or_told(saved);
    }

    pub fn undo_set_edit(&mut self) {
        if let Some(set) = self.set.undo() {
            self.save_set(set);
        }
        self.rebuild_shown();
    }

    fn edit_set(&mut self, change: impl FnOnce(&mut Set) -> Result<()>) {
        let saved = self.set.edit(change);
        self.saved_or_told(saved);
    }

    fn saved_or_told(&mut self, saved: Result<Option<Set>>) {
        self.rebuild_shown();
        match saved {
            Ok(Some(set)) => self.save_set(set),
            Ok(None) => {}
            Err(error) => self.notices.push(Notice::Error(describe(&error))),
        }
    }

    pub(super) fn save_set(&mut self, set: Set) {
        self.set.keep_entry_in_step();
        let request = self.take_request_id();
        self.queries.send(QueryCommand::SaveSet { request, set });
        // An answer on its way is from before this edit.
        if self.set.reread.is_some() {
            self.reread_open_set();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel_with(songs: &[i64]) -> SetPanel {
        let mut set = Set::new(curria::sets::SetId(1), "Friday");
        for (index, &song) in songs.iter().enumerate() {
            set.place(TrackId(song), Place::new(0, index)).unwrap();
        }
        let mut panel = SetPanel::default();
        panel.awaiting(RequestId(1));
        panel.receive(RequestId(1), Vec::new(), set, Vec::new());
        panel
    }

    #[test]
    fn an_edit_that_changes_nothing_is_not_saved_or_kept_for_undo() {
        let mut panel = panel_with(&[1, 2]);

        let saved = panel
            .edit(|set| set.place(TrackId(1), Place::new(0, 0)))
            .unwrap();

        assert!(saved.is_none());
        assert!(!panel.can_undo());
    }

    #[test]
    fn the_selection_follows_a_song_moved_into_the_next_section() {
        let mut panel = panel_with(&[1, 2]);
        panel.select(TrackId(2));

        panel.edit(|set| set.nudge(TrackId(2), true)).unwrap();

        let set = panel.set().unwrap();
        assert_eq!(set.place_of(TrackId(2)), Some(Place::new(1, 0)));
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

        let songs: Vec<_> = panel.set().unwrap().songs().collect();
        assert_eq!(songs, [TrackId(1), TrackId(9), TrackId(2)]);
        assert_eq!(panel.selected(), Some(TrackId(9)));
    }

    #[test]
    fn an_added_song_with_nothing_selected_ends_the_set() {
        let mut panel = panel_with(&[1]);

        panel.add(TrackId(9)).unwrap();

        let set = panel.set().unwrap();
        assert_eq!(set.place_of(TrackId(9)), Some(Place::new(2, 0)));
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
            .edit(|set| set.place(TrackId(2), Place::new(0, 0)))
            .unwrap();

        assert_eq!(panel.landing(), None);
    }
}

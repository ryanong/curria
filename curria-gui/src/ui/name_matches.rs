//! A search's name matches: songs and sets whose names match, above the
//! sound results, or alone when Name is chosen. They are drawn as the rows
//! of the list below them.

use std::ops::Range;

use curria::sets::SetEntry;
use gpui_kit::base::v_flex;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Stateful, StatefulInteractiveElement as _, Styled as _, Window,
    div, prelude::FluentBuilder as _, px, rgb, uniform_list,
};

use crate::look::{self, SELECTED, SURFACE, TEXT_MUTED};
use crate::state::{
    Area, LibraryState, NameRow, NamedSong, Scope, SongOrder, TrackRow, fit_words,
    set_length_words, songs,
};
use crate::ui::name_count::{
    HEADING_HEIGHT, MORE_HEIGHT, RowHeights, first_names, names_above_sounds,
};
use crate::ui::narrow_song_row::NarrowSongRow;
use crate::ui::song_columns::{Columns, ListKind, Place};
use crate::ui::song_menu::selected_row_marker;
use crate::ui::song_row::{ROW_HEIGHT, SongRow, cell, soft, two_lines};

pub struct NameMatches {
    state: Entity<LibraryState>,
    /// The columns of the library's table below, to line up with it.
    columns: Columns,
    /// Beside a set, too narrow for the Intensity and BPM columns.
    narrow: bool,
    /// The height the names share with the sound results.
    height: f32,
}

impl NameMatches {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            columns: Columns::fitting(0.0, ListKind::Songs),
            narrow: false,
            height: 0.0,
        }
    }

    /// Line up with the lists below at this width.
    pub fn fit_to(&mut self, width: f32, narrow: bool, cx: &mut Context<Self>) {
        let columns = Columns::fitting(width, ListKind::Songs);
        if (&columns, narrow) != (&self.columns, self.narrow) {
            self.columns = columns;
            self.narrow = narrow;
            cx.notify();
        }
    }

    pub fn share_height(&mut self, height: f32, cx: &mut Context<Self>) {
        if height != self.height {
            self.height = height;
            cx.notify();
        }
    }

    fn is_beside_set(&self, cx: &App) -> bool {
        matches!(self.state.read(cx).navigation().current(), Area::Set(_))
    }

    /// How many names are listed before "+N more".
    fn count_listed(&self, cx: &App) -> usize {
        let state = self.state.read(cx);
        let matches = state.name_rows().len();
        let finds_sounds = state.search().hits().is_some() && !state.shown_tracks().is_empty();
        if !(state.search().scope().shows_sounds() && finds_sounds) {
            return first_names(matches);
        }
        let heights = if self.is_beside_set(cx) {
            RowHeights::BESIDE_SET
        } else {
            RowHeights::LIBRARY
        };
        names_above_sounds(matches, self.height, heights)
    }

    fn render_rows(&self, places: Range<usize>, cx: &App) -> Vec<AnyElement> {
        let state = self.state.read(cx);
        let (rows, list) = (state.name_rows(), state.name_order());
        let beside_set = self.is_beside_set(cx);
        places
            .filter_map(|place| rows.get(place))
            .map(|row| match row {
                NameRow::Set(entry) => self.set_row(entry, cx),
                NameRow::Song(song) if beside_set => self.narrow_song_row(song, list.clone(), cx),
                NameRow::Song(song) => self.song_row(song, list.clone(), cx),
            })
            .collect()
    }

    fn song_row(&self, song: &NamedSong, list: SongOrder, cx: &App) -> AnyElement {
        let row = TrackRow::of(&song.listed);
        let song = SongRow {
            state: &self.state,
            row: &row,
            list,
        };
        let frame = song.frame(("name-song", row.id.0 as u64), cx);
        self.in_columns(frame, cx, |place| match place {
            Place::Play => Some(song.play_button(cx)),
            Place::Song => Some(song.song(None)),
            Place::Feel => Some(kind("Song")),
            Place::Shape => Some(song.shape(cx)),
            Place::Tempo => Some(song.tempo()),
            Place::Key => Some(song.key(cx)),
            Place::Length => Some(song.length()),
        })
    }

    fn set_row(&self, entry: &SetEntry, cx: &App) -> AnyElement {
        let (id, state) = (entry.id, self.state.clone());
        let frame = div()
            .id(("name-set", id.0 as u64))
            .cursor_pointer()
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.open_area(Area::Set(id));
                    cx.notify();
                })
            });
        self.in_columns(frame, cx, |place| match place {
            Place::Song => Some(two_lines(entry.name.clone(), self.under_set_name(entry))),
            Place::Feel => Some(kind("Set")),
            Place::Length => Some(soft(set_length_words(entry)).into_any_element()),
            Place::Play | Place::Shape | Place::Tempo | Place::Key => None,
        })
    }

    /// `14 songs`, or `Set · 14 songs` where no column says it is a set.
    fn under_set_name(&self, entry: &SetEntry) -> String {
        let count = songs(entry.song_count);
        if self.columns.has(Place::Feel) {
            count
        } else {
            format!("Set · {count}")
        }
    }

    fn in_columns(
        &self,
        frame: Stateful<Div>,
        cx: &App,
        content: impl Fn(Place) -> Option<AnyElement>,
    ) -> AnyElement {
        let cells = self.columns.places().iter().map(|&place| {
            div()
                .flex_none()
                .h_full()
                .w(px(self.columns.width_of(place)))
                .child(cell().children(content(place)))
        });
        frame
            .flex()
            .flex_none()
            .w_full()
            .h(px(ROW_HEIGHT))
            .border_b_1()
            .border_color(cx.theme().table_row_border)
            .hover(|row| row.bg(rgb(SURFACE)))
            .children(cells)
            .into_any_element()
    }

    /// As a suggestion, and a click shows the song in the details.
    fn narrow_song_row(&self, song: &NamedSong, list: SongOrder, cx: &App) -> AnyElement {
        let row = TrackRow::of(&song.listed);
        let (id, state) = (row.id, self.state.clone());
        let selected = self.state.read(cx).navigation().selected() == Some(id);
        NarrowSongRow {
            state: &self.state,
            row: &row,
            list,
            narrow: self.narrow,
            fit_words: fit_words(song),
        }
        .render(cx)
        .cursor_pointer()
        .when(selected, |row| {
            row.relative()
                .bg(rgb(SELECTED))
                .child(selected_row_marker(id, &self.state))
        })
        .on_click(move |_, _, cx: &mut App| {
            state.update(cx, |state, cx| {
                state.select_song(id);
                cx.notify();
            })
        })
        .into_any_element()
    }

    fn more_button(&self, more: usize, cx: &App) -> AnyElement {
        let state = self.state.clone();
        let indent = if self.is_beside_set(cx) {
            4.0
        } else {
            self.columns.width_of(Place::Play)
        };
        div()
            .id("more-names")
            .flex()
            .flex_none()
            .items_center()
            .h(px(MORE_HEIGHT))
            .ml(px(indent))
            .cursor_pointer()
            .text_size(px(look::size::SMALL))
            .text_color(rgb(0x7fe0c4))
            .child(format!("+{more} more"))
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.choose_scope(Scope::Name);
                    cx.notify();
                })
            })
            .into_any_element()
    }

    /// Every match, for as long as the list is.
    fn render_every_name(&self, matches: usize, cx: &mut Context<Self>) -> AnyElement {
        uniform_list(
            "every-name",
            matches,
            cx.processor(|this, places, _, cx| this.render_rows(places, cx)),
        )
        .flex_1()
        .min_h_0()
        .into_any_element()
    }
}

impl Render for NameMatches {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let matches = state.name_rows().len();
        let every = state.search().scope() == Scope::Name;
        let names = v_flex()
            .id("name-matches")
            .w_full()
            .child(section_heading("NAMES".into()));
        if every {
            return names
                .flex_1()
                .min_h_0()
                .child(self.render_every_name(matches, cx));
        }
        let listed = self.count_listed(cx);
        let more = matches - listed;
        names
            .flex_none()
            .children(self.render_rows(0..listed, cx))
            .when(more > 0, |list| list.child(self.more_button(more, cx)))
    }
}

/// `NAMES`, `SOUNDS LIKE SUNDAY DRUMS · 48`.
pub fn section_heading(words: String) -> impl IntoElement {
    div()
        .flex_none()
        .h(px(HEADING_HEIGHT))
        .px(px(8.))
        .pt(px(14.))
        .text_size(px(look::size::CAPTION))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}

/// `Song` or `Set`, where a library row has its tags.
fn kind(word: &'static str) -> AnyElement {
    div()
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(word)
        .into_any_element()
}

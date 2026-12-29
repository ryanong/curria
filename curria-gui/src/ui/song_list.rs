use std::rc::Rc;
use std::sync::Arc;

use curria::ListedTrack;
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Stateful, StatefulInteractiveElement as _, Styled as _, Window, div, px,
    rgb,
};

use crate::look::{self, TEXT, TEXT_MUTED};
use crate::state::{LibraryState, SongOrder, TrackRow, percent};
use crate::track_column::{Sorting, TrackColumn};
use crate::ui::answer_buttons::{AnswerButtons, OnAnswer};
use crate::ui::song_columns::{Columns, GAP, ListKind, Place};
use crate::ui::song_row::{SongRow, cell};
use crate::ui::sound_switch::sound_switch;
use crate::ui::tag_chip::{tag_pill, tag_pill_in_words};

pub const HEADER_HEIGHT: f32 = 36.0;

pub struct SongList {
    state: Entity<LibraryState>,
    tracks: Arc<Vec<ListedTrack>>,
    rows: Vec<TrackRow>,
    order: Vec<usize>,
    /// The songs in the order shown, for next and previous to follow.
    song_order: SongOrder,
    sorting: Option<Sorting>,
    width: f32,
    columns: Columns,
    kind: ListKind,
    feel: FeelColumn,
}

/// What a row says about how its song feels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum FeelColumn {
    #[default]
    Tags,
    /// Its tags, this one first, as the list is about it.
    TagsFrom(String),
    /// The answers for a tag, under this question. The list then keeps its
    /// own order, as the answer keys go from row to row.
    Answers(String),
    /// Whether it has the open sound tag, as a switch.
    Switch,
}

impl SongList {
    pub fn new(state: Entity<LibraryState>, kind: ListKind) -> Self {
        Self {
            state,
            tracks: Arc::default(),
            rows: Vec::new(),
            order: Vec::new(),
            song_order: SongOrder::default(),
            sorting: None,
            width: 0.0,
            columns: Columns::fitting(0.0, kind),
            kind,
            feel: FeelColumn::default(),
        }
    }

    pub fn show_feel(&mut self, feel: FeelColumn) {
        self.feel = feel;
    }

    pub fn is_showing(&self, tracks: &Arc<Vec<ListedTrack>>) -> bool {
        Arc::ptr_eq(&self.tracks, tracks)
    }

    /// Whether these are the songs shown, in the same order.
    pub fn shows_the_same(&self, tracks: &[ListedTrack]) -> bool {
        self.tracks.len() == tracks.len()
            && self
                .tracks
                .iter()
                .zip(tracks)
                .all(|(shown, track)| shown.track.id() == track.track.id())
    }

    pub fn show(&mut self, tracks: Arc<Vec<ListedTrack>>) {
        self.rows = tracks.iter().map(TrackRow::of).collect();
        self.tracks = tracks;
        self.apply_sorting();
    }

    /// Returns whether the columns changed.
    pub fn fit_to(&mut self, width: f32) -> bool {
        self.width = width;
        self.choose_columns()
    }

    fn choose_columns(&mut self) -> bool {
        let columns = Columns::fitting(self.width, self.kind);
        let changed = self.columns != columns;
        self.columns = columns;
        changed
    }

    fn sort_by(&mut self, column: TrackColumn) {
        self.sorting = Sorting::choose(self.sorting, column);
        self.apply_sorting();
    }

    fn apply_sorting(&mut self) {
        let rows = &self.rows;
        self.order = (0..rows.len()).collect();
        if let Some(sorting) = self.sorting {
            self.order
                .sort_by(|&a, &b| sorting.compare(&rows[a], &rows[b]));
        }
        self.song_order = self.order.iter().map(|&row| rows[row].id).collect();
    }

    pub fn song_order(&self) -> SongOrder {
        self.song_order.clone()
    }

    fn row(&self, row_ix: usize) -> &TrackRow {
        &self.rows[self.order[row_ix]]
    }

    fn song_row<'a>(&'a self, row: &'a TrackRow) -> SongRow<'a> {
        SongRow {
            state: &self.state,
            row,
            list: self.song_order(),
        }
    }

    fn sort_arrow(&self, column: TrackColumn) -> &'static str {
        match self.sorting {
            Some(sorting) if sorting.column == column && sorting.descending => " ↓",
            Some(sorting) if sorting.column == column => " ↑",
            _ => "",
        }
    }

    fn sort_button(
        &self,
        column: TrackColumn,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement + use<> {
        let arrow = self.sort_arrow(column);
        div()
            .id(column.name())
            .h_full()
            .flex()
            .items_center()
            .cursor_pointer()
            .text_color(rgb(if arrow.is_empty() { TEXT_MUTED } else { TEXT }))
            .hover(|style| style.text_color(rgb(TEXT)))
            .child(format!("{}{arrow}", column.name()))
            .on_click(cx.listener(move |table, _, _, cx| {
                table.delegate_mut().sort_by(column);
                cx.notify();
            }))
    }

    fn answers(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let library = self.state.read(cx);
        let buttons = AnswerButtons {
            song: row.id,
            title: &row.title,
            offered: library.answers_offered(),
            given: library.answer_in_open_tag(row.id),
            shows_keys: library.navigation().selected() == Some(row.id),
        };
        let state = self.state.clone();
        let on_answer: OnAnswer = Rc::new(move |song, answer, cx| {
            state.update(cx, |state, cx| {
                state.answer_suggested(song, answer);
                cx.notify();
            })
        });
        div()
            .flex()
            .gap_x(px(4.))
            .children(buttons.render(&on_answer, cx))
            .into_any_element()
    }

    /// Whether these are the songs of `tag`.
    fn is_about(&self, tag: &str) -> bool {
        matches!(&self.feel, FeelColumn::TagsFrom(open) if open == tag)
    }

    /// Two tags at most, as small pills, so every row is the same height.
    fn tags(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let colours = self.state.read(cx).tag_colours();
        let tags = match &self.feel {
            FeelColumn::TagsFrom(first) => row.top_tags_from(first),
            _ => row.top_tags(),
        };
        div()
            .flex()
            .gap_x(px(6.))
            .overflow_hidden()
            .children(tags.iter().map(|tag| {
                let colour = colours.of(&tag.name);
                if self.is_about(&tag.name) {
                    tag_pill_in_words(tag, colour).into_any_element()
                } else {
                    tag_pill(tag, colour).into_any_element()
                }
            }))
            .into_any_element()
    }
}

impl TableDelegate for SongList {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.places().len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.order.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        let place = self.columns.places()[col_ix];
        Column::new(format!("{place:?}"), place.name())
            .width(self.columns.width_of(place))
            .p_0()
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let place = self.columns.places()[col_ix];
        let fixed_words = match (&self.feel, place) {
            (FeelColumn::Answers(question), Place::Feel) => Some(question.clone()),
            (FeelColumn::Answers(_), place) => Some(place.name()),
            (FeelColumn::Switch, Place::Feel) => Some("Sound tag".into()),
            _ => None,
        };
        if let Some(words) = fixed_words {
            return div()
                .size_full()
                .flex()
                .items_center()
                .text_size(px(look::size::SMALL))
                .text_color(rgb(TEXT_MUTED))
                .child(words);
        }
        let buttons: Vec<_> = place
            .sorts_by()
            .iter()
            .map(|&column| self.sort_button(column, cx))
            .collect();
        div()
            .size_full()
            .flex()
            .gap(px(GAP))
            .text_size(px(look::size::SMALL))
            .children(buttons)
    }

    fn render_tr(
        &mut self,
        row_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> Stateful<Div> {
        self.song_row(self.row(row_ix)).frame(("row", row_ix), cx)
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let row = self.row(row_ix);
        let song = self.song_row(row);
        let place = self.columns.places()[col_ix];
        cell().child(match place {
            Place::Play => song.play_button(cx),
            Place::Song => {
                let library = self.state.read(cx);
                let to_sound = library.likeness_to_open_sound(row.id).map(percent);
                let why_found = library.why_found(row.id);
                let to_search = why_found.and_then(|reason| reason.likeness.as_deref());
                song.song(to_sound.as_deref().or(to_search))
            }
            Place::Feel => match &self.feel {
                FeelColumn::Answers(_) => self.answers(row, cx),
                FeelColumn::Switch => sound_switch(&self.state, row.id, &row.title, cx),
                FeelColumn::Tags | FeelColumn::TagsFrom(_) => self.tags(row, cx),
            },
            Place::Shape => song.shape(cx),
            Place::Key => song.key(cx),
            Place::Tempo => song.tempo(),
            Place::Length => song.length(),
        })
    }

    fn render_empty(
        &mut self,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let words = self.state.read(cx).nothing_listed();
        div()
            .w_full()
            .py(px(16.))
            .text_color(rgb(TEXT_MUTED))
            .child(words)
    }
}

use std::rc::Rc;
use std::sync::Arc;

use curria::ListedTrack;
use gpui_kit::component::table::{Column, TableDelegate, TableState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, Window, div, px, rgb,
};

use crate::look::{
    self, ACCENT, ON_ACCENT, RAISED, SELECTED, SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT,
};
use crate::state::{LibraryState, SongOrder, TrackRow};
use crate::track_column::{Sorting, TrackColumn};
use crate::ui::answer_buttons::{OnAnswer, answer_buttons};
use crate::ui::controls::{PlayButton, outlined_button};
use crate::ui::set_drag::{DragPreview, DraggedSong};
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::tag_chip::{tag_pill, tag_pill_in_words};

pub const ROW_HEIGHT: f32 = 60.0;
pub const HEADER_HEIGHT: f32 = 36.0;
const GAP: f32 = 14.0;
const NARROWEST_SONG: f32 = 150.0;

/// What sits side by side in a row. Title and artist share a place, as do
/// tags and the suggestion, and each can still be sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Play,
    Song,
    Feel,
    Shape,
    Tempo,
    Key,
    Length,
    Set,
}

impl Place {
    const ALL: [Place; 8] = [
        Self::Play,
        Self::Song,
        Self::Feel,
        Self::Shape,
        Self::Tempo,
        Self::Key,
        Self::Length,
        Self::Set,
    ];

    fn sorts_by(self) -> &'static [TrackColumn] {
        match self {
            Self::Play | Self::Set => &[],
            Self::Song => &[TrackColumn::Title, TrackColumn::Artist],
            Self::Feel => &[TrackColumn::Tags, TrackColumn::Suggestion],
            Self::Shape => &[TrackColumn::Shape],
            Self::Tempo => &[TrackColumn::Tempo],
            Self::Key => &[TrackColumn::Key],
            Self::Length => &[TrackColumn::Length],
        }
    }

    fn name(self) -> String {
        self.sorts_by()
            .iter()
            .map(|column| column.name())
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The song takes whatever room the others leave.
    fn width(self, list_width: f32) -> f32 {
        match self {
            Self::Play => 40.0 + GAP,
            Self::Song => {
                let others: f32 = Self::ALL
                    .iter()
                    .filter(|&&place| place != Self::Song)
                    .map(|place| place.width(0.0))
                    .sum();
                (list_width - others).max(NARROWEST_SONG)
            }
            Self::Feel => 160.0 + GAP,
            Self::Shape => 70.0 + GAP,
            Self::Tempo => 48.0 + GAP,
            Self::Key => 64.0 + GAP,
            Self::Length => 72.0 + GAP,
            Self::Set => 48.0,
        }
    }
}

pub struct SongList {
    state: Entity<LibraryState>,
    tracks: Arc<Vec<ListedTrack>>,
    rows: Vec<TrackRow>,
    order: Vec<usize>,
    /// The songs in the order shown, for next and previous to follow.
    song_order: SongOrder,
    sorting: Option<Sorting>,
    width: f32,
    feel: FeelColumn,
}

/// What a row says about how its song feels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum FeelColumn {
    #[default]
    Tags,
    /// Its tags, this one first, as the list is about it.
    TagsFrom(String),
    /// Yes, Partly and No for this tag. The list then keeps its own order, as
    /// the answer keys go from row to row.
    Answers(String),
}

impl SongList {
    pub fn new(state: Entity<LibraryState>) -> Self {
        Self {
            state,
            tracks: Arc::default(),
            rows: Vec::new(),
            order: Vec::new(),
            song_order: SongOrder::default(),
            sorting: None,
            width: 0.0,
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

    /// Returns whether the width changed.
    pub fn fit_to(&mut self, width: f32) -> bool {
        let changed = self.width != width;
        self.width = width;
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

    fn play_button(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let player = self.state.read(cx).player();
        let loaded = player.has_loaded(row.id);
        let (fill, ink) = if loaded {
            (ACCENT, ON_ACCENT)
        } else {
            (RAISED, TEXT)
        };
        let (id, state, list) = (row.id, self.state.clone(), self.song_order());
        PlayButton {
            playing: loaded && player.is_playing(),
            diameter: 40.0,
            icon: 14.0,
            fill,
            ink,
        }
        .render(SharedString::from(format!("play-{}", id.0)), &row.title, cx)
        .on_click(move |_, _, cx: &mut App| {
            state.update(cx, |state, cx| {
                state.play_or_pause(id, list.clone());
                cx.notify();
            })
        })
        .into_any_element()
    }

    /// Adds the song after the set's selected song, or takes it out.
    fn set_button(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let in_set = self
            .state
            .read(cx)
            .set_panel()
            .set()
            .is_some_and(|set| set.contains(row.id));
        let (sign, action) = if in_set {
            ("−", "Take out of the set")
        } else {
            ("+", "Add to the set")
        };
        let (id, state) = (row.id, self.state.clone());
        outlined_button(SharedString::from(format!("set-{}", id.0)), sign, cx)
            .accessibility_label(format!("{action}: {}", row.title))
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.add_or_remove_song(id);
                    cx.notify();
                })
            })
            .into_any_element()
    }

    fn song(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let reason = self
            .state
            .read(cx)
            .search()
            .reason_for(row.id)
            .map(str::to_string);
        div()
            .w_full()
            .min_w_0()
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.title.clone()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_MUTED))
                    .child(row.artist.clone()),
            )
            .children(reason.map(|reason| {
                div()
                    .truncate()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_SOFT))
                    .child(reason)
            }))
            .into_any_element()
    }

    fn answers(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let given = self.state.read(cx).answer_in_open_tag(row.id);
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
            .children(answer_buttons(
                row.id,
                &row.title,
                given,
                &on_answer,
                cx,
            ))
            .into_any_element()
    }

    /// Two tags at most, as small pills, so every row is the same height.
    /// Whether these are the songs of `tag`.
    fn is_about(&self, tag: &str) -> bool {
        matches!(&self.feel, FeelColumn::TagsFrom(open) if open == tag)
    }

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
            .children(
                tags.iter()
                    .map(|tag| {
                        let colour = colours.of(&tag.name);
                        if self.is_about(&tag.name) {
                            tag_pill_in_words(tag, colour).into_any_element()
                        } else {
                            tag_pill(tag, colour).into_any_element()
                        }
                    }),
            )
            .into_any_element()
    }

    fn shape(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let (id, state, list) = (row.id, self.state.clone(), self.song_order());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.play(id, fraction, list.clone());
                cx.notify();
            })
        });
        let shape = IntensityShape {
            intensity: row.intensity,
            played: self.state.read(cx).player().playhead(id),
            progress: Progress::Playhead,
            height: 28.0,
            on_pick,
        };
        div()
            .w_full()
            .h(px(44.))
            .child(shape.render(SharedString::from(format!("shape-{}", id.0))))
            .into_any_element()
    }
}

impl TableDelegate for SongList {
    fn columns_count(&self, _: &App) -> usize {
        Place::ALL.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        self.order.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        let place = Place::ALL[col_ix];
        Column::new(format!("{place:?}"), place.name())
            .width(place.width(self.width))
            .p_0()
    }

    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        if let FeelColumn::Answers(tag) = &self.feel {
            let words = match Place::ALL[col_ix] {
                Place::Feel => format!("Feels {tag}?"),
                place => place.name(),
            };
            return div()
                .size_full()
                .flex()
                .items_center()
                .text_size(px(look::size::SMALL))
                .text_color(rgb(TEXT_MUTED))
                .child(words);
        }
        let buttons: Vec<_> = Place::ALL[col_ix]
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
        let row = self.row(row_ix);
        let id = row.id;
        let state = self.state.read(cx);
        let selected = state.navigation().selected() == Some(id);
        let loaded = state.player().has_loaded(id);
        let dragged = DraggedSong {
            id,
            title: row.title.clone().into(),
        };
        let select = self.state.clone();
        let row = div()
            .id(("row", row_ix))
            .cursor_pointer()
            .on_click(move |_, _, cx: &mut App| {
                select.update(cx, |state, cx| {
                    state.select_song(id);
                    cx.notify();
                })
            })
            .on_drag(dragged, |song, _, _, cx| {
                cx.new(|_| DragPreview::of(song.title.clone()))
            });
        match (selected, loaded) {
            (true, _) => row.bg(rgb(SELECTED)),
            (false, true) => row.bg(rgb(SURFACE)),
            (false, false) => row,
        }
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let row = self.row(row_ix);
        let cell = div()
            .size_full()
            .flex()
            .items_center()
            .pr(px(if Place::ALL[col_ix] == Place::Set {
                0.0
            } else {
                GAP
            }))
            .text_size(px(look::size::BODY))
            .text_color(rgb(TEXT));
        match Place::ALL[col_ix] {
            Place::Play => cell.child(self.play_button(row, cx)),
            Place::Song => cell.child(self.song(row, cx)),
            Place::Feel => match &self.feel {
                FeelColumn::Answers(_) => cell.child(self.answers(row, cx)),
                FeelColumn::Tags | FeelColumn::TagsFrom(_) => cell.child(self.tags(row, cx)),
            },
            Place::Shape => cell.child(self.shape(row, cx)),
            Place::Key => cell
                .text_size(px(look::size::SMALL))
                .text_color(rgb(TEXT_SOFT))
                .child(self.state.read(cx).key_words(row.id, &row.key)),
            Place::Tempo => cell.text_color(rgb(TEXT_SOFT)).child(row.tempo_words()),
            Place::Length => cell.text_color(rgb(TEXT_SOFT)).child(row.length()),
            Place::Set => cell.child(self.set_button(row, cx)),
        }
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

//! The library as a narrow table beside a set, to suggest what comes next:
//! title with its tag and artist under it, intensity, BPM, key, fit and an
//! add button.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px, rgb, uniform_list,
};

use crate::look::{self, ACCENT, BORDER, SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{LibraryState, TrackRow};
use crate::ui::controls::outlined_button;
use crate::ui::set_drag::{DragPreview, DraggedSong};
use crate::ui::shape::{IntensityShape, Pick, Progress};

const ROW_HEIGHT: f32 = 56.0;
const SHAPE: f32 = 56.0;
const NUMBER: f32 = 32.0;
const FIT: f32 = 36.0;
const ADD: f32 = 44.0;

pub struct NarrowSongList {
    state: Entity<LibraryState>,
    /// Too narrow for the Intensity and BPM columns.
    narrow: bool,
}

impl NarrowSongList {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            state,
            narrow: false,
        }
    }

    /// Leave out Intensity and BPM on a narrow window.
    pub fn fit_to(&mut self, narrow: bool, cx: &mut Context<Self>) {
        if narrow != self.narrow {
            self.narrow = narrow;
            cx.notify();
        }
    }

    fn render_rows(&self, places: Range<usize>, cx: &App) -> Vec<AnyElement> {
        let shown = self.state.read(cx).shown_tracks();
        places
            .filter_map(|place| shown.get(place))
            .map(|listed| self.render_row(&TrackRow::of(listed), cx))
            .collect()
    }

    fn render_row(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let loaded = self.state.read(cx).player().has_loaded(row.id);
        let dragged = DraggedSong {
            id: row.id,
            title: row.title.clone().into(),
        };
        h_flex()
            .id(("narrow-row", row.id.0 as u64))
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(4.))
            .gap(px(8.))
            .rounded(px(8.))
            .text_size(px(look::size::SMALL))
            .hover(|row| row.bg(rgb(SURFACE)))
            .when(loaded, |row| row.bg(rgb(SURFACE)))
            .child(self.words(row, cx))
            .when(!self.narrow, |line| {
                line.child(self.shape(row, cx))
                    .child(cell(NUMBER, bpm_words(row), TEXT_SOFT))
            })
            .child(self.key(row, cx))
            .child(self.fit(row, cx))
            .child(self.set_button(row, cx))
            .on_drag(dragged, |song, _, _, cx| {
                cx.new(|_| DragPreview::of(song.title.clone()))
            })
            .into_any_element()
    }

    fn words(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let colours = self.state.read(cx).tag_colours();
        let tag = row.tags.first().map(|tag| {
            h_flex()
                .flex_none()
                .gap(px(4.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().size(px(6.)).rounded_full().bg(rgb(colours.of(&tag.name))))
                .child(tag.name.clone())
        });
        v_flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .truncate()
                    .text_size(px(look::size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.title.clone()),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(look::size::CAPTION))
                    .children(tag)
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(TEXT_MUTED))
                            .child(row.artist.clone()),
                    ),
            )
            .into_any_element()
    }

    /// The key, yellow when it blends with the compared song's.
    fn key(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let blends = self.state.read(cx).key_blends(row.id);
        cell(NUMBER, row.key.clone(), if blends { ACCENT } else { TEXT_SOFT }).into_any_element()
    }

    /// How well the song fits beside the set's selected song, as "72%".
    fn fit(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let fit = self.state.read(cx).suggestion_fit(row.id);
        cell(FIT, fit.map(|fit| format!("{fit}%")).unwrap_or_default(), TEXT).into_any_element()
    }

    fn shape(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let (id, state) = (row.id, self.state.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.play(id, fraction);
                cx.notify();
            })
        });
        let shape = IntensityShape {
            intensity: row.intensity,
            played: self.state.read(cx).player().playhead(id),
            progress: Progress::Playhead,
            height: 22.0,
            on_pick,
        };
        div()
            .w(px(SHAPE))
            .h(px(ROW_HEIGHT))
            .flex_none()
            .child(shape.render(SharedString::from(format!("narrow-shape-{}", id.0))))
            .into_any_element()
    }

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
        outlined_button(SharedString::from(format!("narrow-set-{}", id.0)), sign, cx)
            .accessibility_label(format!("{action}: {}", row.title))
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.add_or_remove_song(id);
                    cx.notify();
                })
            })
            .into_any_element()
    }
}

impl Render for NarrowSongList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.state.read(cx).shown_tracks().len();
        if count == 0 {
            return div()
                .py(px(16.))
                .text_color(rgb(TEXT_MUTED))
                .child(self.state.read(cx).nothing_listed())
                .into_any_element();
        }
        v_flex()
            .size_full()
            .child(header(self.narrow))
            .child(
                uniform_list(
                    "narrow-songs",
                    count,
                    cx.processor(|this, places, _, cx| this.render_rows(places, cx)),
                )
                .flex_1()
                .min_h_0(),
            )
            .into_any_element()
    }
}

/// Title, Intensity, BPM, Key and Fit over their columns.
fn header(narrow: bool) -> impl IntoElement {
    h_flex()
        .flex_none()
        .min_h(px(28.))
        .px(px(4.))
        .gap(px(8.))
        .border_b_1()
        .border_color(rgb(BORDER))
        .text_size(px(look::size::CAPTION))
        .text_color(rgb(TEXT_MUTED))
        .child(div().flex_1().min_w_0().child("Title"))
        .when(!narrow, |header| {
            header
                .child(div().w(px(SHAPE)).flex_none().child("Intensity"))
                .child(cell(NUMBER, "BPM".into(), TEXT_MUTED))
        })
        .child(cell(NUMBER, "Key".into(), TEXT_MUTED))
        .child(cell(FIT, "Fit".into(), TEXT_MUTED))
        .child(div().w(px(ADD)).flex_none())
}

fn cell(width: f32, words: String, ink: look::Rgb) -> impl IntoElement {
    div()
        .w(px(width))
        .flex_none()
        .text_right()
        .whitespace_nowrap()
        .text_color(rgb(ink))
        .child(words)
}

fn bpm_words(row: &TrackRow) -> String {
    row.bpm.map(|bpm| format!("{bpm:.0}")).unwrap_or_default()
}

//! The library as a narrow table beside a set, to suggest what comes next:
//! title with its tag and artist under it, intensity, BPM, key, fit and an
//! add button.

use std::ops::Range;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, rgb,
    uniform_list,
};

use crate::look::{self, BORDER, TEXT, TEXT_MUTED};
use crate::state::{LibraryState, TrackRow, WhatNext};
use crate::track_column::{Sorting, TrackColumn};
use crate::ui::narrow_song_row::{ADD, FIT, NUMBER, NarrowSongRow, SHAPE, TEMPO};
use crate::ui::nothing_listed::nothing_listed;

pub const HEADER_HEIGHT: f32 = 28.0;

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
        let state = self.state.read(cx);
        let (shown, list) = (state.shown_tracks(), state.shown_order());
        places
            .filter_map(|place| shown.get(place))
            .map(|listed| {
                NarrowSongRow {
                    state: &self.state,
                    row: &TrackRow::of(listed),
                    list: list.clone(),
                    narrow: self.narrow,
                    fit_words: Vec::new(),
                }
                .render(cx)
                .test_support()
                .into_any_element()
            })
            .collect()
    }
}

impl Render for NarrowSongList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.state.read(cx).shown_tracks().len();
        if count == 0 {
            return nothing_listed(&self.state, cx).into_any_element();
        }
        let shows_fit = self.state.read(cx).what_next() != WhatNext::WholeLibrary;
        v_flex()
            .size_full()
            .child(self.header(shows_fit, cx))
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

impl NarrowSongList {
    /// Title, Intensity, BPM, Key and Fit over their columns, each to sort by.
    fn header(&self, shows_fit: bool, cx: &App) -> impl IntoElement + use<> {
        let number = |column, width| {
            self.heading(column, cx, move |heading| heading.w(px(width)).text_right())
        };
        h_flex()
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .px(px(4.))
            .gap(px(8.))
            .border_b_1()
            .border_color(rgb(BORDER))
            .text_size(px(look::size::CAPTION))
            .child(self.heading(TrackColumn::Title, cx, |heading| heading.flex_1().min_w_0()))
            .when(!self.narrow, |header| {
                header
                    .child(self.heading(TrackColumn::Shape, cx, |heading| heading.w(px(SHAPE))))
                    .child(number(TrackColumn::Tempo, TEMPO))
            })
            .child(number(TrackColumn::Key, NUMBER))
            .when(shows_fit, |header| header.child(self.fit_heading(cx)))
            .child(div().w(px(ADD)).flex_none())
    }

    fn heading(
        &self,
        column: TrackColumn,
        cx: &App,
        place: impl FnOnce(Stateful<Div>) -> Stateful<Div>,
    ) -> AnyElement {
        let sorting = self.state.read(cx).set_panel().listed_sorting();
        let arrow = Sorting::arrow(sorting, column).trim();
        let words = format!("{}{arrow}", column.name());
        let button = heading_button(column.name(), words, !arrow.is_empty());
        self.chooses(place(button), move |state| state.sort_beside_set(column))
    }

    /// Best fit first is the usual order, so Fit goes back to it.
    fn fit_heading(&self, cx: &App) -> AnyElement {
        let is_usual = self.state.read(cx).set_panel().listed_sorting().is_none();
        let button = heading_button("Fit", "Fit".into(), is_usual);
        self.chooses(
            button.w(px(FIT)).text_right(),
            LibraryState::stop_sorting_beside_set,
        )
    }

    fn chooses(
        &self,
        heading: Stateful<Div>,
        choose: impl Fn(&mut LibraryState) + 'static,
    ) -> AnyElement {
        let state = self.state.clone();
        heading
            .on_click(move |_, _, cx| {
                state.update(cx, |state, cx| {
                    choose(state);
                    cx.notify();
                })
            })
            .test_support()
            .into_any_element()
    }
}

fn heading_button(name: &str, words: String, in_force: bool) -> Stateful<Div> {
    div()
        .id(SharedString::from(format!("sort-beside-{name}")))
        .flex_none()
        .whitespace_nowrap()
        .cursor_pointer()
        .text_color(rgb(if in_force { TEXT } else { TEXT_MUTED }))
        .hover(|heading| heading.text_color(rgb(TEXT)))
        .child(words)
}

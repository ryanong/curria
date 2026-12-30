//! The library as a narrow table beside a set, to suggest what comes next:
//! title with its tag and artist under it, intensity, BPM, key, fit and an
//! add button.

use std::ops::Range;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, rgb, uniform_list,
};

use crate::look::{self, BORDER, TEXT_MUTED};
use crate::state::{LibraryState, TrackRow, WhatNext};
use crate::ui::narrow_song_row::{ADD, FIT, NUMBER, NarrowSongRow, SHAPE, TEMPO, cell};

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
            return div()
                .py(px(16.))
                .text_color(rgb(TEXT_MUTED))
                .child(self.state.read(cx).nothing_listed())
                .into_any_element();
        }
        let shows_fit = self.state.read(cx).what_next() != WhatNext::WholeLibrary;
        v_flex()
            .size_full()
            .child(header(self.narrow, shows_fit))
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
fn header(narrow: bool, shows_fit: bool) -> impl IntoElement {
    h_flex()
        .flex_none()
        .h(px(HEADER_HEIGHT))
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
                .child(cell(TEMPO, "BPM".into(), TEXT_MUTED))
        })
        .child(cell(NUMBER, "Key".into(), TEXT_MUTED))
        .when(shows_fit, |header| {
            header.child(cell(FIT, "Fit".into(), TEXT_MUTED))
        })
        .child(div().w(px(ADD)).flex_none())
}

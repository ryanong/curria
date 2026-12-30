//! A song beside a set, as a suggestion of what comes next: title with its
//! tag and artist under it, intensity, BPM, key, fit and an add button.

use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{self, ACCENT, SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{LibraryState, SongOrder, TrackRow, WhatNext};
use crate::ui::controls::outlined_button;
use crate::ui::set_drag::{DragPreview, DraggedSong};
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::song_menu::opens_song_menu;
use crate::ui::stacked_key::stacked_key;

pub const ROW_HEIGHT: f32 = 56.0;
pub const SHAPE: f32 = 56.0;
pub const NUMBER: f32 = 32.0;
/// Room for "~138".
pub const TEMPO: f32 = 38.0;
pub const FIT: f32 = 36.0;
pub const ADD: f32 = 44.0;

pub struct NarrowSongRow<'a> {
    pub state: &'a Entity<LibraryState>,
    pub row: &'a TrackRow,
    /// The list it is played from.
    pub list: SongOrder,
    /// Too narrow for the Intensity and BPM columns.
    pub narrow: bool,
    /// How a name match sits beside the set, in place of its tag.
    pub fit_words: Vec<String>,
}

impl NarrowSongRow<'_> {
    pub fn render(&self, cx: &App) -> Stateful<Div> {
        let row = self.row;
        let loaded = self.state.read(cx).player().has_loaded(row.id);
        let dragged = DraggedSong {
            id: row.id,
            title: row.title.clone().into(),
        };
        opens_song_menu(h_flex(), row.id, self.state)
            .id(("narrow-row", row.id.0 as u64))
            .flex_none()
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(4.))
            .gap(px(8.))
            .rounded(px(8.))
            .text_size(px(look::size::SMALL))
            .hover(|row| row.bg(rgb(SURFACE)))
            .when(loaded, |row| row.bg(rgb(SURFACE)))
            .child(self.words(cx))
            .when(!self.narrow, |line| {
                line.child(self.shape(cx))
                    .child(cell(TEMPO, row.tempo.short(), TEXT_SOFT))
            })
            .child(self.key(cx))
            .children(self.fit(cx))
            .child(self.set_button(cx))
            .on_drag(dragged, |song, grabbed_at, _, cx| {
                cx.new(|_| DragPreview::beside_pointer(song.title.clone(), grabbed_at))
            })
    }

    fn words(&self, cx: &App) -> AnyElement {
        v_flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .truncate()
                    .text_size(px(look::size::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.row.title.clone()),
            )
            .child(self.second_line(cx))
            .into_any_element()
    }

    /// How it fits and the artist, or its tag and the artist.
    fn second_line(&self, cx: &App) -> AnyElement {
        let artist = self.row.artist.clone();
        let line = h_flex()
            .gap(px(8.))
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(px(look::size::CAPTION));
        let muted = |words: String| div().truncate().text_color(rgb(TEXT_MUTED)).child(words);
        if self.fit_words.is_empty() {
            return line
                .children(self.tag(cx))
                .child(muted(artist))
                .into_any_element();
        }
        let words: Vec<_> = self.fit_words.iter().cloned().chain([artist]).collect();
        line.child(muted(words.join(" · "))).into_any_element()
    }

    fn tag(&self, cx: &App) -> Option<AnyElement> {
        let tag = self.row.tags.first()?;
        let colour = self.state.read(cx).tag_colours().of(&tag.name);
        Some(
            h_flex()
                .flex_none()
                .gap(px(4.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().size(px(6.)).rounded_full().bg(rgb(colour)))
                .child(tag.name.clone())
                .into_any_element(),
        )
    }

    /// The key, yellow when it blends with the compared song's.
    fn key(&self, cx: &App) -> AnyElement {
        let blends = self.state.read(cx).key_blends(self.row.id);
        let ink = if blends { ACCENT } else { TEXT_SOFT };
        let lines = self.state.read(cx).key_lines(self.row.key.as_ref());
        stacked_key(lines, ink)
            .w(px(NUMBER))
            .text_right()
            .into_any_element()
    }

    /// How well the song fits beside the set's selected song, as "72%". The
    /// whole library has no such column.
    fn fit(&self, cx: &App) -> Option<AnyElement> {
        let state = self.state.read(cx);
        if state.what_next() == WhatNext::WholeLibrary {
            return None;
        }
        let fit = state.suggestion_fit(self.row.id);
        let words = fit.map(|fit| format!("{fit}%")).unwrap_or_default();
        Some(cell(FIT, words, TEXT).into_any_element())
    }

    fn shape(&self, cx: &App) -> AnyElement {
        let (id, state, list) = (self.row.id, self.state.clone(), self.list.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.play(id, fraction, list.clone());
                cx.notify();
            })
        });
        let shape = IntensityShape {
            intensity: self.row.intensity,
            played: self.state.read(cx).player().playhead(id),
            progress: Progress::Playhead,
            height: 22.0,
            on_pick: Some(on_pick),
        };
        div()
            .w(px(SHAPE))
            .h(px(ROW_HEIGHT))
            .flex_none()
            .child(shape.render(SharedString::from(format!("narrow-shape-{}", id.0))))
            .into_any_element()
    }

    fn set_button(&self, cx: &App) -> AnyElement {
        let in_set = self
            .state
            .read(cx)
            .set_panel()
            .set()
            .is_some_and(|set| set.contains(self.row.id));
        let (sign, action) = if in_set {
            ("−", "Take out of the set")
        } else {
            ("+", "Add to the set")
        };
        let (id, state) = (self.row.id, self.state.clone());
        outlined_button(SharedString::from(format!("narrow-set-{}", id.0)), sign, cx)
            .accessibility_label(format!("{action}: {}", self.row.title))
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.add_or_remove_song(id);
                    cx.notify();
                })
            })
            .into_any_element()
    }
}

pub fn cell(width: f32, words: String, ink: look::Rgb) -> impl IntoElement {
    div()
        .w(px(width))
        .flex_none()
        .text_right()
        .whitespace_nowrap()
        .text_color(rgb(ink))
        .child(words)
}

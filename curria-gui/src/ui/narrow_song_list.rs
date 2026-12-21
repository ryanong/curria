//! The library as a narrow list, beside an expanded set: each song's
//! tag, key and artist share one line under its title.

use std::ops::Range;
use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px, rgb, uniform_list,
};

use crate::look::{self, ACCENT, ON_ACCENT, RAISED, SURFACE, TEXT, TEXT_MUTED};
use crate::state::{LibraryState, TrackRow};
use crate::ui::controls::{PlayButton, outlined_button};
use crate::ui::set_drag::{DragPreview, DraggedSong};
use crate::ui::shape::{IntensityShape, Pick, Progress};

const ROW_HEIGHT: f32 = 76.0;

pub struct NarrowSongList {
    state: Entity<LibraryState>,
}

impl NarrowSongList {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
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
            .gap(px(10.))
            .border_b_1()
            .border_color(rgb(SURFACE))
            .when(loaded, |row| row.bg(rgb(SURFACE)))
            .child(self.play_button(row, cx))
            .child(self.words(row, cx))
            .children(self.fit(row, cx))
            .child(self.shape(row, cx))
            .child(self.set_button(row, cx))
            .on_drag(dragged, |song, _, _, cx| {
                cx.new(|_| DragPreview::of(song.title.clone()))
            })
            .into_any_element()
    }

    fn words(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let colours = self.state.read(cx).tag_colours();
        let tag = row.tags.first().map(|tag| {
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(colours.of(&tag.name)))
                .child(tag.words())
        });
        v_flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .child(
                div()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(row.title.clone()),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(look::size::SMALL))
                    .children(tag)
                    .child(self.state.read(cx).key_words(row.id, &row.key))
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(TEXT_MUTED))
                            .child(row.artist.clone()),
                    ),
            )
            .into_any_element()
    }

    /// How well the song fits beside the set's selected song, as "72%".
    fn fit(&self, row: &TrackRow, cx: &App) -> Option<AnyElement> {
        let fit = self.state.read(cx).suggestion_fit(row.id)?;
        Some(
            div()
                .flex_none()
                .w(px(40.))
                .text_right()
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{fit}%"))
                .into_any_element(),
        )
    }

    fn play_button(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let player = self.state.read(cx).player();
        let loaded = player.has_loaded(row.id);
        let (fill, ink) = if loaded {
            (ACCENT, ON_ACCENT)
        } else {
            (RAISED, TEXT)
        };
        let (id, state) = (row.id, self.state.clone());
        PlayButton {
            playing: loaded && player.is_playing(),
            diameter: 40.0,
            icon: 14.0,
            fill,
            ink,
        }
        .render(
            SharedString::from(format!("narrow-play-{}", id.0)),
            &row.title,
            cx,
        )
        .on_click(move |_, _, cx: &mut App| {
            state.update(cx, |state, cx| {
                state.play_or_pause(id);
                cx.notify();
            })
        })
        .into_any_element()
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
            height: 28.0,
            on_pick,
        };
        div()
            .w(px(64.))
            .h(px(44.))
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
        uniform_list(
            "narrow-songs",
            count,
            cx.processor(|this, places, _, cx| this.render_rows(places, cx)),
        )
        .size_full()
        .into_any_element()
    }
}

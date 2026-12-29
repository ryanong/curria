//! The songs the user hid, opened from Settings, to play and show again.

use std::ops::Range;

use curria::ListedTrack;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, Styled as _, TestSupportExt as _, Window, div,
    prelude::FluentBuilder as _, px, rgb, uniform_list,
};

use crate::look::{self, ACCENT, PAGE_MARGIN, TEXT_MUTED};
use crate::state::{Area, LibraryState, TrackRow};
use crate::ui::controls::{outlined_button, plain_button};
use crate::ui::song_columns::GAP;
use crate::ui::song_menu::opens_song_menu;
use crate::ui::song_row::{ROW_HEIGHT, SongRow};
use crate::ui::words::headline;

pub struct HiddenSongsScreen {
    state: Entity<LibraryState>,
}

impl HiddenSongsScreen {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn render_songs(&self, count: usize, cx: &mut Context<Self>) -> AnyElement {
        if count == 0 {
            return div()
                .id("no-hidden-songs")
                .test_support()
                .text_color(rgb(TEXT_MUTED))
                .child("No songs are hidden.")
                .into_any_element();
        }
        uniform_list(
            "hidden-songs",
            count,
            cx.processor(|this, places, _, cx| this.render_rows(places, cx)),
        )
        .flex_1()
        .min_h_0()
        .into_any_element()
    }

    fn render_rows(&self, places: Range<usize>, cx: &App) -> Vec<AnyElement> {
        let hidden = self.state.read(cx).tracks().hidden();
        places
            .filter_map(|place| hidden.get(place))
            .map(|listed| self.render_row(listed, cx))
            .collect()
    }

    fn render_row(&self, listed: &ListedTrack, cx: &App) -> AnyElement {
        let row = TrackRow::of(listed);
        let song = SongRow {
            state: &self.state,
            row: &row,
            list: self.state.read(cx).hidden_order(),
        };
        opens_song_menu(h_flex(), row.id, &self.state)
            .w_full()
            .h(px(ROW_HEIGHT))
            .gap(px(GAP))
            .child(song.play_button(cx))
            .child(div().flex_1().min_w_0().child(song.song(None)))
            .child(div().flex_none().child(song.length()))
            .child(self.show_again_button(&row, cx))
            .into_any_element()
    }

    fn show_again_button(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let (song, state) = (row.id, self.state.clone());
        let id = SharedString::from(format!("show-again-{}", song.0));
        outlined_button(id, "Show again", cx)
            .accessibility_label(format!("Show {} again", row.title))
            .on_click(move |_, _, cx: &mut App| {
                state.update(cx, |state, cx| {
                    state.show_song_again(song);
                    cx.notify();
                })
            })
            .into_any_element()
    }
}

impl Render for HiddenSongsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.state.read(cx).tracks().hidden().len();
        v_flex()
            .id("hidden-songs-screen")
            .test_support()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(20.))
            .gap(px(14.))
            .child(
                h_flex().child(
                    plain_button("back-to-settings", "‹ Settings", ACCENT, cx)
                        .px(px(0.))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.change(cx, |state| state.open_area(Area::Settings))
                        })),
                ),
            )
            .child(headline("Hidden songs".into(), look::size::TAG))
            .when(count > 0, |page| {
                page.child(div().text_color(rgb(TEXT_MUTED)).child(
                    "Curria does not list or suggest these. They stay in your sets, and your \
                     answers for them still teach.",
                ))
            })
            .child(self.render_songs(count, cx))
    }
}

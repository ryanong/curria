//! Beside a set, on one line: a menu to choose between songs that could go
//! before or after its selected song, songs to go between it and the next, and
//! the whole library; the song itself; and Clear while a filter is on.

use gpui_kit::base::h_flex;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Window, div, px, rgb,
};

use crate::look::{self, RAISED, TEXT, TEXT_SOFT};
use crate::state::{LibraryState, WhatNext};
use crate::ui::controls::filled_button;
use crate::ui::filter_row::clear_filters_button;

const HEIGHT: f32 = 32.0;

pub struct CompareBar {
    state: Entity<LibraryState>,
}

impl CompareBar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }

    fn what_next_menu(&self, cx: &App) -> impl IntoElement + use<> {
        let chosen = self.state.read(cx).what_next().short_name();
        let state = self.state.clone();
        filled_button("what-next", chosen, RAISED, TEXT, cx)
            .dropdown_caret(true)
            .flex_none()
            .h(px(HEIGHT))
            .px(px(10.))
            .rounded(px(9.))
            .text_size(px(look::size::SMALL))
            .accessibility_label(format!("What to list: {chosen}"))
            .dropdown_menu(move |menu, _, cx| {
                WhatNext::ALL.into_iter().fold(menu, |menu, choice| {
                    menu.item(what_next_item(choice, &state, cx))
                })
            })
    }
}

fn what_next_item(choice: WhatNext, state: &Entity<LibraryState>, cx: &App) -> PopupMenuItem {
    let now = state.read(cx);
    let state = state.clone();
    PopupMenuItem::new(choice.name())
        .checked(now.what_next() == choice)
        .disabled(!now.can_choose(choice))
        .on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.choose_what_next(choice);
                cx.notify();
            })
        })
}

/// `Ke Ahi`, or `Ke Ahi → Odo` between two songs.
fn fitting_to(state: &LibraryState) -> SharedString {
    if state.what_next() == WhatNext::WholeLibrary {
        return SharedString::default();
    }
    let Some(from) = state.compared_song() else {
        return "Choose a song in the set".into();
    };
    let from = from.track.display_title();
    let next = state
        .song_after_selected()
        .filter(|_| state.what_next() == WhatNext::Between);
    match next {
        Some(next) => format!("{from} → {}", next.track.display_title()).into(),
        None => from.to_string().into(),
    }
}

impl Render for CompareBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let clears = state.has_filters_on();
        h_flex()
            .h(px(HEIGHT))
            .gap(px(8.))
            .child(self.what_next_menu(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_SOFT))
                    .child(fitting_to(state)),
            )
            .children(clears.then(|| clear_filters_button(&self.state, cx)))
    }
}

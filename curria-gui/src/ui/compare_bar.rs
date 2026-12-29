//! Beside a set, on one line: a menu to choose between songs that could go
//! before or after its selected song, songs to go between it and the next, and
//! the whole library; the song itself; and a menu to narrow by intensity.

use curria::sets::Direction;
use gpui_kit::base::h_flex;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::{
    Anchor, App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::look::{self, RAISED, TEXT, TEXT_SOFT};
use crate::state::{LibraryState, WhatNext};
use crate::ui::controls::filled_button;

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
        menu_button("what-next", chosen, cx)
            .accessibility_label(format!("What to list: {chosen}"))
            .dropdown_menu(move |menu, _, cx| {
                WhatNext::ALL.into_iter().fold(menu, |menu, choice| {
                    menu.item(what_next_item(choice, &state, cx))
                })
            })
    }

    fn direction_menu(&self, cx: &App) -> impl IntoElement + use<> {
        let direction = self.state.read(cx).set_panel().direction();
        let state = self.state.clone();
        menu_button("direction", short_direction_name(direction), cx)
            .accessibility_label(format!("Intensity: {}", direction_name(direction)))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                std::iter::once(None)
                    .chain(Direction::ALL.into_iter().map(Some))
                    .fold(menu, |menu, direction| {
                        menu.item(direction_item(direction, &state, cx))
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

fn direction_item(
    direction: Option<Direction>,
    state: &Entity<LibraryState>,
    cx: &App,
) -> PopupMenuItem {
    let chosen = state.read(cx).set_panel().direction() == direction;
    let state = state.clone();
    PopupMenuItem::new(direction_name(direction))
        .checked(chosen)
        .on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.choose_direction(direction);
                cx.notify();
            })
        })
}

fn direction_name(direction: Option<Direction>) -> &'static str {
    direction.map_or("Any", Direction::name)
}

/// Short enough to leave the song's name some room in the smallest window.
fn short_direction_name(direction: Option<Direction>) -> &'static str {
    match direction {
        Some(Direction::MoreIntense) => "Intense",
        other => direction_name(other),
    }
}

fn menu_button(id: &'static str, words: &'static str, cx: &App) -> Button {
    filled_button(id, words, RAISED, TEXT, cx)
        .dropdown_caret(true)
        .flex_none()
        .h(px(HEIGHT))
        .px(px(10.))
        .rounded(px(9.))
        .text_size(px(look::size::SMALL))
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
        let narrows = state.what_next() != WhatNext::Between && state.compared_song().is_some();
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
            .children(narrows.then(|| self.direction_menu(cx)))
    }
}

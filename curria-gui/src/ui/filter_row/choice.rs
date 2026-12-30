//! The choices inside the filters' menus.

use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::{
    App, Entity, FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, px,
    rgb,
};

use super::{change_filters, colours};
use crate::look::{self, TEXT_MUTED};
use crate::state::LibraryState;
use crate::ui::controls::{filled_button, keyed_button};

const HEIGHT: f32 = 36.0;

pub fn choice(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    chosen: bool,
    cx: &App,
) -> Button {
    let (fill, ink) = colours(chosen);
    choice_in(id, words, chosen, fill, ink, cx)
}

/// A choice in colours of its own.
pub fn choice_in(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    chosen: bool,
    fill: look::Rgb,
    ink: look::Rgb,
    cx: &App,
) -> Button {
    filled_button(id.into(), words, fill, ink, cx)
        .small()
        .toggled(chosen)
        .h(px(HEIGHT))
        .px(px(10.))
        .rounded(px(9.))
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::MEDIUM)
}

/// A choice after a dot of its colour, as a personal tag has.
pub fn dotted_choice(
    id: impl Into<SharedString>,
    name: &str,
    dot: look::Rgb,
    chosen: bool,
    cx: &App,
) -> Button {
    let (fill, ink) = colours(chosen);
    let dot = div().size(px(8.)).rounded_full().bg(rgb(dot));
    let words = div()
        .text_size(px(look::size::SMALL))
        .child(name.to_string());
    keyed_button(
        id.into(),
        [dot.into_any_element(), words.into_any_element()],
        rgb(fill).into(),
        ink,
        cx,
    )
    .accessibility_label(name.to_string())
    .toggled(chosen)
    .h(px(HEIGHT))
    .px(px(10.))
    .rounded(px(9.))
    .font_weight(FontWeight::MEDIUM)
}

pub fn heading(words: &'static str) -> impl IntoElement {
    div()
        .text_size(px(look::size::CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}

pub fn not_in_a_set(state: &Entity<LibraryState>, cx: &App) -> Button {
    let now = state.read(cx);
    let words = match now.is_beside_a_set() {
        true => "Not in another set",
        false => "Not in a set",
    };
    let chosen = now.filters().not_in_a_set;
    let state = state.clone();
    choice("filter-not-in-a-set", words, chosen, cx).on_click(move |_, _, cx| {
        change_filters(&state, cx, |filters| filters.not_in_a_set = !chosen)
    })
}

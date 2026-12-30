//! The filters the row has no room for.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::Button;
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::change_filters;
use super::choice::{choice, heading, not_in_a_set};
use super::one_of::length_name;
use super::tags_menu::tag_choices;
use crate::state::{FilterKind, LengthFilter, LibraryState};

const WIDTH: f32 = 340.0;
/// More scrolls past this, to stay inside the smallest window.
const TALLEST: f32 = 340.0;

pub fn more_menu(kinds: &[FilterKind], state: &Entity<LibraryState>, cx: &App) -> AnyElement {
    let sections = kinds.iter().map(|kind| section(*kind, state, cx));
    div()
        .id("more-filters")
        .w(px(WIDTH))
        .max_h(px(TALLEST))
        .overflow_y_scroll()
        .child(v_flex().gap(px(12.)).children(sections))
        .into_any_element()
}

fn section(kind: FilterKind, state: &Entity<LibraryState>, cx: &App) -> AnyElement {
    match kind {
        FilterKind::Length => lengths(state, cx),
        FilterKind::Tags => tag_choices(state, cx),
        FilterKind::NotInASet => h_flex().child(not_in_a_set(state, cx)).into_any_element(),
        FilterKind::Key | FilterKind::Bpm | FilterKind::Intensity => {
            unreachable!("every row has room for {}", kind.name())
        }
    }
}

fn lengths(state: &Entity<LibraryState>, cx: &App) -> AnyElement {
    let choices: Vec<_> = std::iter::once(None)
        .chain(LengthFilter::ALL.map(Some))
        .map(|length| length_choice(length, state, cx))
        .collect();
    v_flex()
        .gap(px(8.))
        .child(heading("LENGTH"))
        .child(h_flex().flex_wrap().gap(px(6.)).children(choices))
        .into_any_element()
}

fn length_choice(length: Option<LengthFilter>, state: &Entity<LibraryState>, cx: &App) -> Button {
    let chosen = state.read(cx).filters().length == length;
    let name = length_name(length);
    let state = state.clone();
    choice(name, name, chosen, cx).on_click(move |_, _, cx| {
        change_filters(&state, cx, |filters| filters.length = length);
    })
}

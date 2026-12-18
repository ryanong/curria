//! With a journey song selected: the library narrowed to songs similar to
//! it, more intense or calmer.

use curria::journeys::Direction;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::look::{BACKGROUND, RAISED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::LibraryState;
use crate::ui::controls::filled_button;

pub struct CompareBar {
    state: Entity<LibraryState>,
}

impl CompareBar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }

    fn choice(&self, direction: Option<Direction>, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.state.read(cx).journey_panel().direction() == direction;
        let (fill, ink) = if chosen {
            (TEXT, BACKGROUND)
        } else {
            (RAISED, TEXT_SOFT)
        };
        let name = direction.map_or("Any", Direction::name);
        filled_button(
            SharedString::from(format!("compare-{name}")),
            name,
            fill,
            ink,
            cx,
        )
        .rounded(px(9.))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.choose_direction(direction);
                cx.notify();
            })
        }))
        .into_any_element()
    }
}

impl Render for CompareBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(title) = self
            .state
            .read(cx)
            .compared_song()
            .map(|song| song.track.display_title().to_string())
        else {
            return div().into_any_element();
        };
        let choices: Vec<_> = std::iter::once(None)
            .chain(Direction::ALL.into_iter().map(Some))
            .map(|direction| self.choice(direction, cx))
            .collect();
        v_flex()
            .mt(px(14.))
            .gap(px(6.))
            .child(
                h_flex()
                    .gap(px(5.))
                    .text_color(rgb(TEXT_MUTED))
                    .child("Compared with")
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(TEXT))
                            .child(title),
                    ),
            )
            .child(h_flex().flex_wrap().gap(px(6.)).children(choices))
            .into_any_element()
    }
}

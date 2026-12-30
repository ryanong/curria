//! The 24 keys round the wheel, written as chosen in Settings.

use curria::features::MusicalKey;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::Button;
use gpui_kit::{
    AnyElement, Context, Entity, IntoElement, ParentElement as _, Styled as _, div, px, rgb,
};

use super::change_filters;
use super::choice::{choice, choice_in};
use crate::look::{self, ACCENT, RAISED, TEXT_MUTED};
use crate::state::{KeyFilter, LibraryState, RowKey};
use gpui_kit::component::popover::PopoverState;

/// Short enough for every key to show in the smallest window.
const KEYS_IN_A_ROW: usize = 4;
const KEY_WIDTH: f32 = 80.0;
const GAP: f32 = 6.0;

pub fn key_menu(state: &Entity<LibraryState>, cx: &mut Context<PopoverState>) -> AnyElement {
    let keys: Vec<_> = MusicalKey::all().collect();
    let rows: Vec<_> = keys
        .chunks(KEYS_IN_A_ROW)
        .map(|row| {
            let keys = row.iter().map(|key| key_choice(*key, state, cx));
            h_flex().gap(px(GAP)).children(keys.collect::<Vec<_>>())
        })
        .collect();
    let fitted = state.read(cx).fitted_to();
    let blends = fitted.has_key().then(|| {
        let chosen = state.read(cx).filters().key == KeyFilter::Blends;
        chooses(
            blending_choice(chosen, "All that blend", "key-blends", cx).flex_1(),
            KeyFilter::Blends,
            state,
            cx,
        )
    });
    let any_chosen = !state.read(cx).filters().key.is_on(&fitted);
    let any = choice("key-any", "Any key", any_chosen, cx).flex_1();
    v_flex()
        .gap(px(GAP))
        .child(
            h_flex()
                .gap(px(GAP))
                .child(chooses(any, KeyFilter::Any, state, cx))
                .children(blends),
        )
        .children(rows)
        .children(fitted.has_key().then(|| {
            div()
                .text_size(px(look::size::CAPTION))
                .text_color(rgb(TEXT_MUTED))
                .child("Yellow keys blend.")
        }))
        .into_any_element()
}

/// A key's button, yellow when it blends with the songs to fit.
fn key_choice(
    key: MusicalKey,
    state: &Entity<LibraryState>,
    cx: &mut Context<PopoverState>,
) -> Button {
    let now = state.read(cx);
    let words = RowKey::Known(key).words(now.key_notation());
    let chosen = now.filters().key == KeyFilter::Is(key);
    let id = format!("key-{}", key.camelot());
    let button = match now.fitted_to().blends(Some(key)) {
        true => blending_choice(chosen, words, id, cx),
        false => choice(id, words, chosen, cx),
    };
    let button = button.w(px(KEY_WIDTH)).px(px(4.));
    chooses(button, KeyFilter::Is(key), state, cx)
}

fn blending_choice(
    chosen: bool,
    words: impl Into<gpui_kit::SharedString>,
    id: impl Into<gpui_kit::SharedString>,
    cx: &gpui_kit::App,
) -> Button {
    match chosen {
        true => choice(id, words, chosen, cx),
        false => choice_in(id, words, chosen, RAISED, ACCENT, cx),
    }
}

/// Choosing a key closes the menu, as only one can be chosen.
fn chooses(
    button: Button,
    key: KeyFilter,
    state: &Entity<LibraryState>,
    cx: &mut Context<PopoverState>,
) -> Button {
    let state = state.clone();
    button.on_click(cx.listener(move |menu, _, window, cx| {
        change_filters(&state, cx, |filters| filters.key = key);
        menu.dismiss(window, cx);
    }))
}

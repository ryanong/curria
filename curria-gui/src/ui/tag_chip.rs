use gpui_kit::{FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgb};

use crate::look::{self, SELECTED, TEXT, TEXT_MUTED};
use crate::state::RowTag;

/// A tag in the song list, in its own colour.
pub fn tag_name(tag: &RowTag, colour: look::Rgb) -> impl IntoElement {
    div()
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(colour))
        .child(tag.words())
}

/// A tag in the player.
pub fn tag_chip(tag: &RowTag, colour: look::Rgb) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .gap_2()
        .px(px(10.))
        .py(px(4.))
        .rounded(px(7.))
        .bg(rgb(SELECTED))
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(TEXT))
        .child(div().size(px(8.)).rounded_full().bg(rgb(colour)))
        .child(tag.words())
}

pub fn suggestion(words: String) -> impl IntoElement {
    div()
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(TEXT_MUTED))
        .child(words)
}

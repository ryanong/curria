use gpui_kit::{FontWeight, IntoElement, ParentElement as _, Styled as _, div, px, rgb};

use crate::look::{self, SELECTED, TEXT, TEXT_MUTED};
use crate::state::RowTag;

/// A tag in a song table: a small pill in its own colour, softer when the
/// song only partly has it.
pub fn tag_pill(tag: &RowTag, colour: look::Rgb) -> impl IntoElement {
    pill(tag, tag.name.clone(), colour)
}

/// The same pill, saying in words when the song only partly has the tag.
pub fn tag_pill_in_words(tag: &RowTag, colour: look::Rgb) -> impl IntoElement {
    pill(tag, tag.words(), colour)
}

fn pill(tag: &RowTag, words: String, colour: look::Rgb) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(5.))
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .bg(rgb(SELECTED))
        .text_size(px(look::size::CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if tag.partly { TEXT_MUTED } else { TEXT }))
        .child(div().size(px(6.)).rounded_full().bg(rgb(colour)))
        .child(words)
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

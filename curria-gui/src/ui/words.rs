use gpui_kit::base::v_flex;
use gpui_kit::{
    FontWeight, IntoElement, ParentElement as _, SharedString, Styled as _, div, px, rgb,
};

use crate::look::{self, TEXT_MUTED};

pub fn headline(words: String, size: f32) -> impl IntoElement {
    div()
        .font_family(look::font::DISPLAY)
        .font_weight(FontWeight::BOLD)
        .text_size(px(size))
        .line_height(px(size))
        .child(words)
}

pub fn clock(secs: f64) -> String {
    let whole = secs as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

/// The title of part of a screen, and what that part is for.
pub fn section(title: &'static str, purpose: impl Into<SharedString>) -> impl IntoElement {
    v_flex()
        .gap(px(6.))
        .child(
            div()
                .text_size(px(look::size::SECTION))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(div().text_color(rgb(TEXT_MUTED)).child(purpose.into()))
}

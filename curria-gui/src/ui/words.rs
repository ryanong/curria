use gpui_kit::{FontWeight, IntoElement, ParentElement as _, Styled as _, div, px};

use crate::look;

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

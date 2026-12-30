//! A song's key as every song list draws it.

use gpui_kit::{Div, ParentElement as _, Styled as _, div, px, relative, rgb};

use crate::look::{self, Rgb};

/// How much softer than the first line the second is.
const SECOND_LINE_OPACITY: f32 = 0.75;

/// The first line in the list's own text size, and a second, when both
/// notations are chosen, smaller and softer below it.
pub fn stacked_key(lines: Vec<String>, ink: Rgb) -> Div {
    let mut lines = lines.into_iter();
    div()
        .flex_none()
        .whitespace_nowrap()
        .line_height(relative(1.2))
        .text_color(rgb(ink))
        .children(lines.next())
        .children(lines.map(|line| {
            div()
                .text_size(px(look::size::CAPTION))
                .opacity(SECOND_LINE_OPACITY)
                .child(line)
        }))
}

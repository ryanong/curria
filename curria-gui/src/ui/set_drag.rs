//! What is carried while dragging onto a journey, and how it looks on the way.

use curria::catalog::TrackId;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, div, px,
    rgb,
};

use crate::look::{self, BORDER, RAISED, TEXT};

/// A song from the library or the journey.
#[derive(Clone)]
pub struct DraggedSong {
    pub id: TrackId,
    pub title: SharedString,
}

/// A section of the journey, by where it is now.
#[derive(Clone)]
pub struct DraggedSection {
    pub index: usize,
    pub name: SharedString,
}

/// The label that follows the pointer.
pub struct DragPreview {
    words: SharedString,
}

impl DragPreview {
    pub fn of(words: SharedString) -> Self {
        Self { words }
    }
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(10.))
            .py(px(6.))
            .rounded(px(6.))
            .bg(rgb(RAISED))
            .border_1()
            .border_color(rgb(BORDER))
            .text_size(px(look::size::SMALL))
            .text_color(rgb(TEXT))
            .child(self.words.clone())
    }
}

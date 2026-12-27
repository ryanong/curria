//! What is carried while dragging onto a set, and how it looks on the way.

use curria::catalog::TrackId;
use gpui_kit::{
    Context, IntoElement, ParentElement as _, Pixels, Point, Render, SharedString, Styled as _,
    Window, div, point, px, rgb,
};

use crate::look::{self, BORDER, RAISED, TEXT};

/// A song from the library or the set.
#[derive(Clone)]
pub struct DraggedSong {
    pub id: TrackId,
    pub title: SharedString,
}

/// A section of the set, by where it is now.
#[derive(Clone)]
pub struct DraggedSection {
    pub index: usize,
    pub name: SharedString,
}

/// The label that follows the pointer.
pub struct DragPreview {
    words: SharedString,
    /// From where the dragged row's corner would be.
    offset: Point<Pixels>,
}

impl DragPreview {
    pub fn of(words: SharedString) -> Self {
        Self {
            words,
            offset: Point::default(),
        }
    }

    /// Under the pointer's right, wherever on its row a song was grabbed, so
    /// what it is over can be read.
    pub fn beside_pointer(words: SharedString, grabbed_at: Point<Pixels>) -> Self {
        Self {
            words,
            offset: grabbed_at + point(px(12.), px(12.)),
        }
    }
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let label = div()
            .px(px(10.))
            .py(px(6.))
            .rounded(px(6.))
            .bg(rgb(RAISED))
            .border_1()
            .border_color(rgb(BORDER))
            .text_size(px(look::size::SMALL))
            .text_color(rgb(TEXT))
            .child(self.words.clone());
        div().pl(self.offset.x).pt(self.offset.y).child(label)
    }
}

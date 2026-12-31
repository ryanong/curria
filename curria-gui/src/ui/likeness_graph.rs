//! How likeness falls from the closest song on, with the songs above the line
//! marked. Dragging along it moves the line.

use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    App, AppContext as _, Bounds, Context, DragMoveEvent, Entity, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Pixels, Point, Render,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div, fill,
    point, px, rgb, size,
};

use crate::look::{self, ACCENT, RAISED, TEXT_SOFT};
use crate::state::{LibraryState, SoundLine, ordinal};

const BELOW_LINE: look::Rgb = 0x5c7a72;
const LEAST_HEIGHT: f32 = 3.0;
/// Bars at least this wide have a gap between them.
const GAP_FROM: f32 = 3.0;

/// The graph's line, being carried along it.
#[derive(Clone)]
struct AlongGraph;

/// What is carried stays where it is drawn, so nothing follows the pointer.
pub struct NoPreview;

impl Render for NoPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub fn likeness_graph(
    line: &SoundLine,
    height: f32,
    state: &Entity<LibraryState>,
) -> impl IntoElement + use<> {
    let captions = [
        "Closest song".to_string(),
        "Drag to where it levels off".to_string(),
        format!("{} song", ordinal(line.songs().len())),
    ];
    v_flex()
        .flex_none()
        .px(px(16.))
        .pt(px(12.))
        .pb(px(10.))
        .gap(px(6.))
        .rounded(px(12.))
        .bg(rgb(RAISED))
        .child(bars(line, height, state))
        .child(
            h_flex()
                .justify_between()
                .text_size(px(look::size::SMALL))
                .text_color(rgb(TEXT_SOFT))
                .children(captions),
        )
}

fn bars(line: &SoundLine, height: f32, state: &Entity<LibraryState>) -> impl IntoElement + use<> {
    let count = line.songs().len();
    let above = line.above();
    let likenesses: Vec<f32> = line.songs().iter().map(|song| song.likeness).collect();
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let measured = bounds.clone();
    let drawing = canvas(
        move |bounds, _, _| measured.set(bounds),
        move |bounds, (), window, _| paint_bars(bounds, &likenesses, above, window),
    )
    .size_full();
    let (pressed, dragged) = (state.clone(), state.clone());
    div()
        .id("likeness-graph")
        .aria_label("How alike the songs are. Drag to move the line.")
        .w_full()
        .h(px(height))
        .cursor_ew_resize()
        .child(drawing)
        .on_mouse_down(MouseButton::Left, move |event, _, cx| {
            move_line(&pressed, count, bounds.get(), event.position, cx)
        })
        .on_drag(AlongGraph, |_, _, _, cx| cx.new(|_| NoPreview))
        .on_drag_move(move |event: &DragMoveEvent<AlongGraph>, _, cx| {
            move_line(&dragged, count, event.bounds, event.event.position, cx)
        })
        .test_support()
}

fn move_line(
    state: &Entity<LibraryState>,
    songs: usize,
    graph: Bounds<Pixels>,
    pointer: Point<Pixels>,
    cx: &mut App,
) {
    let along = (pointer.x - graph.left()) / graph.size.width;
    let nth = (along.clamp(0.0, 1.0) * songs as f32).floor() as usize + 1;
    state.update(cx, |state, cx| {
        state.move_sound_line_below(nth);
        cx.notify();
    });
}

/// A bar for each song, or for each point across when there are more songs.
fn paint_bars(bounds: Bounds<Pixels>, likenesses: &[f32], above: usize, window: &mut Window) {
    let Some(&highest) = likenesses.first() else {
        return;
    };
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let bars = likenesses.len().min(width as usize);
    let step = width / bars as f32;
    let gap = if step >= GAP_FROM { 1.0 } else { 0.0 };
    for bar in 0..bars {
        let song = bar * likenesses.len() / bars;
        let tall =
            (likenesses[song] / highest.max(f32::EPSILON) * height).clamp(LEAST_HEIGHT, height);
        let colour = if song < above { ACCENT } else { BELOW_LINE };
        window.paint_quad(fill(
            Bounds::new(
                point(
                    bounds.left() + px(bar as f32 * step),
                    bounds.bottom() - px(tall),
                ),
                size(px(step - gap), px(tall)),
            ),
            rgb(colour),
        ));
    }
}

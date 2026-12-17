use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, ClickEvent, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, div, fill, point, px, rgb, size,
    white,
};

use crate::look::{self, RAISED, Rgb, TEXT_MUTED};
use crate::state::SHAPE_PARTS;

const UNPLAYED_OPACITY: f32 = 0.38;

pub type Pick = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// How a shape shows the part that has been played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// A line where the song is.
    Playhead,
    /// The part still to come is dimmed.
    Dimmed,
}

pub struct IntensityShape {
    pub intensity: Option<[f32; SHAPE_PARTS]>,
    pub played: Option<f32>,
    pub progress: Progress,
    /// The shape is this tall, in the middle of an area that is all clickable.
    pub height: f32,
    pub on_pick: Pick,
}

impl IntensityShape {
    pub fn render(self, id: impl Into<gpui_kit::ElementId>) -> impl IntoElement {
        let Self {
            intensity,
            played,
            progress,
            height,
            on_pick,
        } = self;
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let drawing = canvas(
            move |bounds, _, _| measured.set(bounds),
            move |bounds, _, window, _| {
                let Some(intensity) = intensity else {
                    return paint_unmeasured(bounds, window);
                };
                paint_columns(
                    centred(bounds, height),
                    &intensity,
                    unplayed_from(played, progress),
                    window,
                );
                if let (Progress::Playhead, Some(played)) = (progress, played) {
                    paint_playhead(bounds, played, window);
                }
            },
        )
        .size_full();

        div()
            .id(id)
            .relative()
            .size_full()
            .cursor_pointer()
            .child(drawing)
            .children(intensity.is_none().then(not_measured))
            .on_click(move |event: &ClickEvent, window, cx| {
                on_pick(fraction_along(event, bounds.get()), window, cx)
            })
    }
}

fn not_measured() -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .whitespace_nowrap()
        .text_color(rgb(TEXT_MUTED))
        .text_size(px(look::size::CAPTION))
        .child("Not measured")
}

fn fraction_along(event: &ClickEvent, bounds: Bounds<Pixels>) -> f32 {
    let Some(position) = event.mouse_position() else {
        return 0.0;
    };
    let width = f32::from(bounds.size.width);
    if width > 0.0 {
        (f32::from(position.x - bounds.origin.x) / width).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn unplayed_from(played: Option<f32>, progress: Progress) -> f32 {
    match progress {
        Progress::Dimmed => played.unwrap_or(0.0),
        Progress::Playhead => 1.0,
    }
}

fn centred(bounds: Bounds<Pixels>, height: f32) -> Bounds<Pixels> {
    let above = (f32::from(bounds.size.height) - height) / 2.0;
    Bounds::new(
        point(bounds.origin.x, bounds.origin.y + px(above)),
        size(bounds.size.width, px(height)),
    )
}

fn paint_columns(
    bounds: Bounds<Pixels>,
    intensity: &[f32],
    unplayed_from: f32,
    window: &mut Window,
) {
    let columns = look::columns(Some(intensity));
    let count = columns.len() as f32;
    let scale = window.scale_factor();
    // Edges on whole device pixels, so neighbouring columns meet without a seam.
    let edge = |index: f32| {
        let x = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * index / count;
        (x * scale).round() / scale
    };
    for (index, column) in columns.iter().enumerate() {
        let (left, right) = (edge(index as f32), edge(index as f32 + 1.0));
        let tall = bounds.size.height * column.height;
        let area = Bounds::new(
            point(px(left), bounds.bottom() - tall),
            size(px(right - left), tall),
        );
        let played = (index as f32 + 0.5) / count <= unplayed_from;
        paint_column(
            area,
            column.colour,
            if played { 1.0 } else { UNPLAYED_OPACITY },
            window,
        );
    }
}

fn paint_column(area: Bounds<Pixels>, colour: Rgb, opacity: f32, window: &mut Window) {
    window.paint_quad(fill(
        area,
        gpui_kit::Hsla::from(rgb(colour)).opacity(opacity),
    ));
}

fn paint_playhead(bounds: Bounds<Pixels>, played: f32, window: &mut Window) {
    let left = bounds.origin.x + bounds.size.width * played - px(1.0);
    window.paint_quad(fill(
        Bounds::new(
            point(left, bounds.origin.y),
            size(px(2.0), bounds.size.height),
        ),
        white(),
    ));
}

fn paint_unmeasured(bounds: Bounds<Pixels>, window: &mut Window) {
    let line = Bounds::new(
        point(bounds.origin.x, bounds.bottom() - px(8.0)),
        size(bounds.size.width, px(1.0)),
    );
    window.paint_quad(fill(line, rgb(RAISED)));
}

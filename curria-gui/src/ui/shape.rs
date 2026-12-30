use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::{
    App, Bounds, ClickEvent, DispatchPhase, Hitbox, HitboxBehavior, Hsla, InteractiveElement as _,
    IntoElement, MouseMoveEvent, ParentElement as _, Pixels, Point,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, canvas, div, fill,
    point, prelude::FluentBuilder as _, px, rgb, size, white,
};

use crate::look::{self, RAISED, SoftEdge, TEXT_MUTED};
use crate::state::SHAPE_PARTS;

const UNPLAYED_OPACITY: f32 = 0.38;

pub type Pick = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// How a shape shows the part that has been played, besides a line where the
/// song is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Progress {
    /// The line alone.
    Playhead,
    /// The part still to come is dimmed as well.
    Dimmed,
}

pub struct IntensityShape {
    pub intensity: Option<[f32; SHAPE_PARTS]>,
    pub played: Option<f32>,
    pub progress: Progress,
    /// The shape is this tall, in the middle of an area that is all clickable.
    pub height: f32,
    /// Plays from the point clicked. `None` when a click does not play.
    pub on_pick: Option<Pick>,
}

impl IntensityShape {
    pub fn render(self, id: impl Into<gpui_kit::ElementId>) -> impl IntoElement {
        self.render_pointed(id, None)
    }

    /// As `render`, and `on_point` hears how far along the pointer is.
    pub fn render_pointed(
        self,
        id: impl Into<gpui_kit::ElementId>,
        on_point: Option<Pick>,
    ) -> impl IntoElement {
        self.draw(id, on_point, true)
    }

    /// As `render_pointed`, without words on an unmeasured song: for shapes
    /// too narrow to hold them.
    pub fn render_unlabelled(
        self,
        id: impl Into<gpui_kit::ElementId>,
        on_point: Option<Pick>,
    ) -> impl IntoElement {
        self.draw(id, on_point, false)
    }

    fn draw(
        self,
        id: impl Into<gpui_kit::ElementId>,
        on_point: Option<Pick>,
        label: bool,
    ) -> impl IntoElement {
        let Self {
            intensity,
            played,
            progress,
            height,
            on_pick,
        } = self;
        let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
        let measured = bounds.clone();
        let plays = on_pick.is_some();
        let drawing = canvas(
            move |bounds, window, _| {
                measured.set(bounds);
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds, hitbox, window, cx| {
                match intensity {
                    Some(intensity) => paint_shape(
                        centred(bounds, height),
                        &intensity,
                        unplayed_from(played, progress),
                        window,
                    ),
                    None => paint_unmeasured(bounds, window),
                }
                if let Some(played) = played.filter(|_| intensity.is_some()) {
                    paint_playhead(bounds, played, window);
                }
                if plays {
                    paint_line_under_pointer(hitbox, window, cx);
                }
            },
        )
        .size_full();

        div()
            .id(id)
            .relative()
            .size_full()
            .child(drawing)
            .children((label && intensity.is_none()).then(not_measured))
            .when_some(on_pick, |shape, on_pick| {
                let bounds = bounds.clone();
                shape
                    .cursor_pointer()
                    .on_click(move |event: &ClickEvent, window, cx| {
                        let at = event.mouse_position().unwrap_or_default();
                        on_pick(fraction_at(at, bounds.get()), window, cx)
                    })
            })
            .when_some(on_point, |shape, on_point| {
                shape.on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
                    on_point(fraction_at(event.position, bounds.get()), window, cx)
                })
            })
            .test_support()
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

fn fraction_at(position: Point<Pixels>, bounds: Bounds<Pixels>) -> f32 {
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

/// One slice for each device pixel across, so the colours run on without steps
/// and the part that has been played ends exactly where the song is.
fn paint_shape(bounds: Bounds<Pixels>, intensity: &[f32], unplayed_from: f32, window: &mut Window) {
    let scale = window.scale_factor();
    let first = (f32::from(bounds.left()) * scale).round();
    let across = (f32::from(bounds.right()) * scale).round() - first;
    let bottom = (f32::from(bounds.bottom()) * scale).round();
    let tall = f32::from(bounds.size.height) * scale;
    let top_at = |x: f32| bottom - tall * look::slice_at(intensity, x / across).height;
    for nth in 0..across as usize {
        let left = nth as f32;
        let moment = (left + 0.5) / across;
        let opacity = if moment <= unplayed_from {
            1.0
        } else {
            UNPLAYED_OPACITY
        };
        let colour = Hsla::from(rgb(look::slice_at(intensity, moment).colour)).opacity(opacity);
        let edge = SoftEdge::between(top_at(left), top_at(left + 1.0));
        let mut paint = |from: f32, to: f32, covered: f32| {
            let area = Bounds::new(
                point(px((first + left) / scale), px(from / scale)),
                size(px(1.0 / scale), px((to - from) / scale)),
            );
            window.paint_quad(fill(area, colour.opacity(covered)));
        };
        paint(edge.solid_from(), bottom, 1.0);
        for (row, covered) in edge.partly_covered() {
            paint(row, row + 1.0, covered);
        }
    }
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

/// Where a click would play from, thinner than the line where the song is.
fn paint_line_under_pointer(hitbox: Hitbox, window: &mut Window, cx: &App) {
    let is_pointed = hitbox.is_hovered(window) && !cx.has_active_drag();
    if is_pointed {
        let bounds = hitbox.bounds;
        let line = Bounds::new(
            point(window.mouse_position().x, bounds.origin.y),
            size(px(1.0), bounds.size.height),
        );
        window.paint_quad(fill(line, white()));
    }
    paint_again_as_pointer_moves(hitbox, is_pointed, window);
}

/// `was_pointed` also paints once more as the pointer leaves.
fn paint_again_as_pointer_moves(hitbox: Hitbox, was_pointed: bool, window: &mut Window) {
    let view = window.current_view();
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture && (was_pointed || hitbox.is_hovered(window)) {
            cx.notify(view);
        }
    });
}

fn paint_unmeasured(bounds: Bounds<Pixels>, window: &mut Window) {
    let line = Bounds::new(
        point(bounds.origin.x, bounds.bottom() - px(8.0)),
        size(bounds.size.width, px(1.0)),
    );
    window.paint_quad(fill(line, rgb(RAISED)));
}

//! Scrolling a list while something carried is held near its top or bottom.

use std::time::Duration;

use gpui_kit::{
    App, Bounds, MouseButton, MouseMoveEvent, Pixels, PlatformInput, Point, ScrollHandle, Window,
    point, px,
};

pub const SCROLL_EVERY: Duration = Duration::from_millis(16);
const SCROLL_STEP: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
}

impl Edge {
    /// The edge `position` is within `reach` of, or beyond.
    pub fn near(list: Bounds<Pixels>, position: Point<Pixels>, reach: f32) -> Option<Self> {
        if position.y < list.top() + px(reach) {
            Some(Self::Top)
        } else if position.y > list.bottom() - px(reach) {
            Some(Self::Bottom)
        } else {
            None
        }
    }

    /// Scroll one step towards this edge. Returns whether there was anything
    /// further to show.
    pub fn scroll(self, list: &ScrollHandle) -> bool {
        let step = match self {
            Self::Top => px(SCROLL_STEP),
            Self::Bottom => px(-SCROLL_STEP),
        };
        let before = list.offset();
        let after = (before.y + step).clamp(-list.max_offset().y, px(0.));
        list.set_offset(point(before.x, after));
        after != before.y
    }
}

/// The rows moved under a pointer that did not, so say where it is.
pub fn point_again(window: &mut Window, cx: &mut App) {
    let still = MouseMoveEvent {
        position: window.mouse_position(),
        pressed_button: Some(MouseButton::Left),
        modifiers: window.modifiers(),
    };
    if cx.has_active_drag() {
        window.dispatch_event(PlatformInput::MouseMove(still), cx);
    }
}

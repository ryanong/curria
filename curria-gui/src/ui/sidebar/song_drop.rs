//! A song carried over the sidebar: what it is over takes it when let go,
//! holding it over a closed folder expands it, and near the top or bottom of
//! the lists they scroll.

use std::time::Duration;

use curria::SongTarget;
use curria::sets::FolderId;
use gpui_kit::{
    AnyElement, App, Bounds, Context, Div, DragMoveEvent, InteractiveElement as _, IntoElement,
    MouseButton, MouseMoveEvent, ParentElement, Pixels, PlatformInput, Point, ScrollHandle,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, Task,
    TestSupportExt as _, Window, deferred, div, point, prelude::FluentBuilder as _, px, rgb,
};

use super::Sidebar;
use crate::look::{self, ACCENT, BORDER, RAISED, TEXT};
use crate::state::SidebarChoice;
use crate::ui::set_drag::DraggedSong;

/// How long a song is held over a closed folder before it expands.
const HOLD: Duration = Duration::from_millis(600);
/// How near the top or bottom of the lists a song makes them scroll.
const EDGE: f32 = 36.0;
const SCROLL_STEP: f32 = 8.0;
const SCROLL_EVERY: Duration = Duration::from_millis(16);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edge {
    Top,
    Bottom,
}

/// The song being carried over the sidebar, if any.
#[derive(Default)]
pub(super) struct SongDrop {
    lists: ScrollHandle,
    over: Option<SidebarChoice>,
    /// Expands the closed folder it is over, unless it moves off first.
    hold: Option<Task<()>>,
    edge: Option<Edge>,
    is_scrolling: bool,
}

impl SongDrop {
    fn forget(&mut self) {
        *self = Self {
            lists: self.lists.clone(),
            is_scrolling: self.is_scrolling,
            ..Self::default()
        };
    }

    /// Rows scrolled out of sight are still where they would be drawn.
    fn is_in_sight(&self, position: Point<Pixels>) -> bool {
        self.lists.bounds().contains(&position)
    }

    /// Scroll one step towards the edge the song is near. Returns whether
    /// there was anything further to show.
    fn scroll_step(&self) -> bool {
        let step = match self.edge {
            Some(Edge::Top) => px(SCROLL_STEP),
            Some(Edge::Bottom) => px(-SCROLL_STEP),
            None => return false,
        };
        let before = self.lists.offset();
        let after = (before.y + step).clamp(-self.lists.max_offset().y, px(0.));
        self.lists.set_offset(point(before.x, after));
        after != before.y
    }
}

impl Sidebar {
    // ── Rows ────────────────────────────────────────────────────────────

    /// Take songs on a row that opens a set or tag, and notice one carried
    /// over it or over a folder.
    pub(super) fn takes_songs(
        &self,
        row: Stateful<Div>,
        choice: &SidebarChoice,
        words: &str,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let row = match choice.song_target() {
            Some(target) => self.adds_dropped_song(row, target, cx),
            None if matches!(choice, SidebarChoice::Folder(_)) => row,
            None => return row,
        };
        let is_over = cx.has_active_drag() && self.song_drop.over.as_ref() == Some(choice);
        let choice = choice.clone();
        row.on_drag_move(cx.listener(
            move |this, event: &DragMoveEvent<DraggedSong>, window, cx| {
                let position = event.event.position;
                let is_over =
                    event.bounds.contains(&position) && this.song_drop.is_in_sight(position);
                this.song_moved(&choice, is_over, window, cx);
            },
        ))
        .when(collapsed && is_over, |row| row.child(name_beside(words)))
    }

    fn adds_dropped_song(
        &self,
        row: Stateful<Div>,
        target: SongTarget,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        row.drag_over::<DraggedSong>(|style, _, _, _| {
            style.border_color(rgb(ACCENT)).text_color(rgb(TEXT))
        })
        .on_drop(cx.listener(move |this, song: &DraggedSong, _, cx| {
            this.song_drop.forget();
            this.change(cx, |state| state.add_song(song.id, target.clone()));
        }))
    }

    fn song_moved(
        &mut self,
        choice: &SidebarChoice,
        is_over: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was_over = self.song_drop.over.as_ref() == Some(choice);
        if is_over == was_over {
            return;
        }
        self.song_drop.over = is_over.then(|| choice.clone());
        self.song_drop.hold = match choice {
            SidebarChoice::Folder(folder) if is_over => {
                Some(self.expand_if_held(*folder, window, cx))
            }
            _ => None,
        };
        cx.notify();
    }

    fn expand_if_held(
        &self,
        folder: FolderId,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(HOLD).await;
            // The sidebar may have closed with its window.
            let _ = this.update(cx, |this, cx| {
                if cx.has_active_drag() {
                    this.change(cx, |state| state.expand_folder(folder));
                }
            });
        })
    }

    // ── The lists ───────────────────────────────────────────────────────

    /// Everything between the top and bottom entries. It scrolls by the
    /// wheel, and while a song is held near its top or bottom.
    pub(super) fn scrolling_list(
        &self,
        cx: &mut Context<Self>,
    ) -> impl ParentElement + IntoElement + use<> {
        super::scrolling_list()
            .track_scroll(&self.song_drop.lists)
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<DraggedSong>, window, cx| {
                    this.song_drop.edge = edge_near(event.bounds, event.event.position);
                    this.scroll_while_near_edge(window, cx);
                }),
            )
            .test_support()
    }

    fn scroll_while_near_edge(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.song_drop.is_scrolling || self.song_drop.edge.is_none() {
            return;
        }
        self.song_drop.is_scrolling = true;
        cx.spawn_in(window, async move |this, cx| {
            while let Ok(true) = this.update(cx, |this, cx| this.scroll_once(cx)) {
                cx.background_executor().timer(SCROLL_EVERY).await;
                if cx.update(point_again).is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    fn scroll_once(&mut self, cx: &mut Context<Self>) -> bool {
        self.song_drop.is_scrolling = cx.has_active_drag() && self.song_drop.scroll_step();
        cx.notify();
        self.song_drop.is_scrolling
    }
}

/// The rows moved under a pointer that did not, so say where it is.
fn point_again(window: &mut Window, cx: &mut App) {
    let still = MouseMoveEvent {
        position: window.mouse_position(),
        pressed_button: Some(MouseButton::Left),
        modifiers: window.modifiers(),
    };
    if cx.has_active_drag() {
        window.dispatch_event(PlatformInput::MouseMove(still), cx);
    }
}

fn edge_near(lists: Bounds<Pixels>, position: Point<Pixels>) -> Option<Edge> {
    if !lists.contains(&position) {
        return None;
    }
    if position.y < lists.top() + px(EDGE) {
        Some(Edge::Top)
    } else if position.y > lists.bottom() - px(EDGE) {
        Some(Edge::Bottom)
    } else {
        None
    }
}

/// The name of an icon in the collapsed sidebar, over what is beside it.
fn name_beside(words: &str) -> AnyElement {
    let name = div()
        .id("song-is-over")
        .test_support()
        .px(px(10.))
        .py(px(6.))
        .rounded(px(6.))
        .bg(rgb(RAISED))
        .border_1()
        .border_color(rgb(BORDER))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT))
        .whitespace_nowrap()
        .aria_label(SharedString::from(words.to_string()))
        .child(words.to_string());
    div()
        .absolute()
        .left_full()
        .ml(px(16.))
        .child(deferred(name))
        .into_any_element()
}

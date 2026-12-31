//! Every song beside a sound, most alike first, with a line to drag among
//! them: for making a sound tag, and for adjusting a saved one.

use std::ops::Range;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Disableable as _;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, DragMoveEvent, Entity, FontWeight,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Role, ScrollStrategy,
    StatefulInteractiveElement as _, Styled as _, Subscription, TestSupportExt as _,
    UniformListScrollHandle, Window, div, px, rgb, uniform_list,
};

use crate::look::{
    self, ACCENT, BORDER, ON_ACCENT, PAGE_MARGIN, RAISED, SELECTED, TEXT, TEXT_MUTED,
};
use crate::state::{LibraryState, SongOrder, TrackRow, percent, songs};
use crate::ui::controls::{filled_button, plain_button};
use crate::ui::edge_scroll::{Edge, SCROLL_EVERY, point_again};
use crate::ui::likeness_graph::{NoPreview, likeness_graph};
use crate::ui::song_row::SongRow;
use crate::ui::words::headline;

const ROW_HEIGHT: f32 = 44.0;
const PLAY: f32 = 40.0;
const GAP: f32 = 12.0;
const SHAPE: f32 = 70.0;
const LIKENESS: f32 = 58.0;
const LENGTH: f32 = 46.0;
/// How near the top or bottom of the list the line makes it scroll.
const EDGE: f32 = 40.0;

/// The line, being carried through the list.
#[derive(Clone)]
struct CarriedLine;

/// The sound and the place of its line that the list last showed.
#[derive(Clone, PartialEq, Eq)]
struct InSight {
    phrase: String,
    above: usize,
}

pub struct SoundLineView {
    state: Entity<LibraryState>,
    list: UniformListScrollHandle,
    in_sight: Option<InSight>,
    /// Where the line is held, while it is carried through the list.
    edge: Option<Edge>,
    is_scrolling: bool,
    _state_changes: Subscription,
}

impl SoundLineView {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |this, _, cx| {
            this.keep_line_in_sight(cx);
            cx.notify();
        });
        Self {
            state,
            list: UniformListScrollHandle::new(),
            in_sight: None,
            edge: None,
            is_scrolling: false,
            _state_changes: state_changes,
        }
    }

    /// The list opens on the line, and follows it when a key or the graph
    /// moves it.
    fn keep_line_in_sight(&mut self, cx: &App) {
        let now = self.line_now(cx);
        if now == self.in_sight {
            return;
        }
        if let Some(line) = &now {
            let is_new = self
                .in_sight
                .as_ref()
                .is_none_or(|before| before.phrase != line.phrase);
            if is_new {
                self.list
                    .scroll_to_item_strict(line.above, ScrollStrategy::Center);
            } else {
                self.list.scroll_to_item(line.above, ScrollStrategy::Center);
            }
        }
        self.in_sight = now;
    }

    fn line_now(&self, cx: &App) -> Option<InSight> {
        self.state.read(cx).sound_line().map(|line| InSight {
            phrase: line.phrase().to_string(),
            above: line.above(),
        })
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    // ── Carrying the line ───────────────────────────────────────────────

    fn line_carried(
        &mut self,
        event: &DragMoveEvent<CarriedLine>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pointer = event.event.position;
        let scrolled = self.list.0.borrow().base_handle.offset().y;
        let down_the_list = f32::from(pointer.y - event.bounds.top() - scrolled);
        let songs_above = (down_the_list / ROW_HEIGHT).max(0.0) as usize;
        self.change(cx, |state| state.move_sound_line_below(songs_above));
        // It is under the pointer, so the list has no need to follow it.
        self.in_sight = self.line_now(cx);
        self.edge = Edge::near(event.bounds, pointer, EDGE);
        self.scroll_while_near_edge(window, cx);
    }

    fn scroll_while_near_edge(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.is_scrolling || self.edge.is_none() {
            return;
        }
        self.is_scrolling = true;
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
        let list = self.list.0.borrow().base_handle.clone();
        self.is_scrolling =
            cx.has_active_drag() && self.edge.is_some_and(|edge| edge.scroll(&list));
        cx.notify();
        self.is_scrolling
    }

    // ── Drawing ─────────────────────────────────────────────────────────

    fn render_heading(&self, is_low: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let phrase = state
            .sound_line()
            .map_or(String::new(), |line| line.phrase().to_string());
        let nothing_to_tag = !state.is_adjusting_sound()
            && state
                .sound_line()
                .is_some_and(|line| line.songs_with_sound() == 0);
        let keep = filled_button(
            "keep-line",
            state.keep_sound_line_words(),
            ACCENT,
            ON_ACCENT,
            cx,
        )
        .h(px(40.))
        .flex_none()
        .disabled(nothing_to_tag || state.is_keeping_sound_line())
        .on_click(cx.listener(|this, _, _, cx| this.change(cx, LibraryState::keep_sound_line)));
        let cancel = state.can_cancel_sound_line().then(|| {
            plain_button("cancel-line", "Cancel", TEXT, cx)
                .h(px(40.))
                .flex_none()
                .on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::leave_sound_line)),
                )
        });
        h_flex()
            .flex_none()
            .items_start()
            .gap(px(8.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(headline(phrase, if is_low { 28. } else { 36. }))
                    .child(
                        div()
                            .text_color(rgb(TEXT_MUTED))
                            .child(state.sound_line_words()),
                    ),
            )
            .children(cancel)
            .child(keep)
    }

    fn render_rows(&self, places: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(line) = self.state.read(cx).sound_line() else {
            return Vec::new();
        };
        let (above, order) = (line.above(), line.order());
        places
            .map(|place| match place.cmp(&above) {
                std::cmp::Ordering::Less => self.render_song(place, &order, cx),
                std::cmp::Ordering::Equal => self.render_line(cx),
                std::cmp::Ordering::Greater => self.render_song(place - 1, &order, cx),
            })
            .collect()
    }

    fn render_line(&self, cx: &App) -> AnyElement {
        let is_carried = cx.has_active_drag();
        let having = self
            .state
            .read(cx)
            .sound_line()
            .map_or(0, |line| line.songs_with_sound());
        h_flex()
            .id("sound-line")
            .role(Role::Slider)
            .aria_label(format!(
                "Move the line. {} would have this sound. Use the up and down arrow keys.",
                songs(having)
            ))
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(11.))
            .gap(px(GAP + 11.))
            .border_t_2()
            .border_color(rgb(ACCENT))
            .bg(rgb(if is_carried { SELECTED } else { RAISED }))
            .text_size(px(look::size::SMALL))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(ACCENT))
            .cursor_ns_resize()
            .child(handle())
            .child("Drag this line. Songs above it have the sound.")
            .on_drag(CarriedLine, |_, _, _, cx| cx.new(|_| NoPreview))
            .test_support()
            .into_any_element()
    }

    fn render_song(&self, nth: usize, list: &SongOrder, cx: &App) -> AnyElement {
        let state = self.state.read(cx);
        let Some((song, has_sound)) = state
            .sound_line()
            .map(|line| (&line.songs()[nth], line.has_sound(nth)))
        else {
            return song_frame().into_any_element();
        };
        // Taken out of the library since they were listed.
        let Some(listed) = state.tracks().find(song.track_id) else {
            return song_frame().into_any_element();
        };
        let row = TrackRow::of(listed);
        let song_row = SongRow {
            state: &self.state,
            row: &row,
            list: list.clone(),
        };
        song_frame()
            .text_color(rgb(if has_sound { TEXT } else { TEXT_MUTED }))
            .child(
                div()
                    .flex_none()
                    .w(px(PLAY))
                    .child(song_row.play_button(cx)),
            )
            .child(div().flex_1().min_w_0().child(song_row.song(None)))
            .child(div().flex_none().w(px(SHAPE)).child(song_row.shape()))
            .child(number(LIKENESS).child(percent(song.likeness)))
            .child(number(LENGTH).child(row.length()))
            .into_any_element()
    }
}

fn song_frame() -> Div {
    h_flex()
        .w_full()
        .h(px(ROW_HEIGHT))
        .gap(px(GAP))
        .border_b_1()
        .border_color(rgb(RAISED))
        .line_height(px(19.))
}

fn number(width: f32) -> Div {
    div().flex_none().w(px(width)).text_right()
}

/// Two bars, for something that can be dragged.
fn handle() -> impl IntoElement {
    let bar = || div().w(px(12.)).h(px(2.)).rounded(px(1.)).bg(rgb(ACCENT));
    v_flex().flex_none().gap(px(4.)).child(bar()).child(bar())
}

fn column_names() -> impl IntoElement {
    h_flex()
        .flex_none()
        .h(px(34.))
        .gap(px(GAP))
        .border_b_1()
        .border_color(rgb(BORDER))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(px(PLAY + GAP))
                .child("Title, artist"),
        )
        .child(div().flex_none().w(px(SHAPE)).child("Intensity"))
        .child(number(LIKENESS).child("Likeness"))
        .child(number(LENGTH).child("Length"))
}

impl Render for SoundLineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_low = f32::from(window.viewport_size().height) < look::LOW_WINDOW;
        let heading = self.render_heading(is_low, cx);
        let line = self.state.read(cx).sound_line();
        let rows = line.map_or(0, |line| line.songs().len() + 1);
        let graph =
            line.map(|line| likeness_graph(line, if is_low { 32. } else { 56. }, &self.state));
        let list = uniform_list(
            "sound-songs",
            rows,
            cx.processor(|this, places, _, cx| this.render_rows(places, cx)),
        )
        .track_scroll(&self.list)
        .size_full();
        v_flex()
            .size_full()
            .px(px(PAGE_MARGIN))
            .pt(px(if is_low { 16. } else { 26. }))
            .child(heading)
            .child(div().flex_none().h(px(if is_low { 8. } else { 14. })))
            .children(graph)
            .child(column_names())
            .child(
                div()
                    .id("sound-list")
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .on_drag_move(cx.listener(Self::line_carried))
                    .test_support(),
            )
    }
}

//! The real main window on a made-up library, for pressing keys and clicking.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::TrackId;
use curria_gui::state::{Area, LibraryState};
use curria_gui::ui::MainWindow;
use curria_gui::ui::shortcuts;
use curria_gui::workers::Event;
use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, ClipboardItem, ElementId, Entity, HeadlessAppContext,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, PlatformInput, Point,
    ScrollDelta, WindowBounds, WindowOptions, point, px, size,
};

use super::{library_of, state_encoding, state_on, text_like_example};

pub struct Ui {
    cx: HeadlessAppContext,
    state: Entity<LibraryState>,
    events: flume::Receiver<Event>,
    window: AnyWindowHandle,
}

impl Ui {
    pub fn with_songs(name: &str, songs: &[&str]) -> Self {
        Self::on(library_of(name, songs))
    }

    pub fn on(library: PathBuf) -> Self {
        Self::sized(library, 1280., 860.)
    }

    pub fn sized(library: PathBuf, width: f32, height: f32) -> Self {
        Self::showing(state_on(&library), width, height)
    }

    /// A window as small as it gets, where every description sounds like
    /// "example".
    pub fn small_with_sounds(library: PathBuf) -> Self {
        Self::showing(state_encoding(&library, text_like_example), 960., 600.)
    }

    fn showing(
        (state, events): (LibraryState, flume::Receiver<Event>),
        width: f32,
        height: f32,
    ) -> Self {
        let mut cx = HeadlessAppContext::with_platform(
            gpui_kit::platform::current_platform(true).text_system(),
            std::sync::Arc::new(curria_gui::ui::Assets),
            gpui_kit::platform::current_headless_renderer,
        );
        cx.update(|cx| {
            gpui_kit::init(cx);
            curria_gui::ui::dress(cx).expect("failed to load the fonts");
            shortcuts::install(cx);
        });
        let state = cx.update(|cx| cx.new(|_| state));
        let opening = cx.update(|cx| {
            let state = state.clone();
            gpui_kit::open_window(window_options(width, height), cx, move |window, cx| {
                cx.new(|cx| MainWindow::new(state, window, cx))
            })
        });
        cx.run_until_parked();
        let (window, _) = finished(opening).expect("the window did not open");
        let mut ui = Self {
            cx,
            state,
            events,
            window,
        };
        ui.until(|state| !state.tracks().is_empty());
        ui
    }

    pub fn until(&mut self, reached: impl Fn(&LibraryState) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.read(&reached) {
            let event = self
                .events
                .recv_deadline(deadline)
                .expect("the app never got there");
            self.act(|state| state.apply(event));
        }
    }

    /// Apply what the workers send for a moment, so a pause would arrive.
    pub fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_millis(300);
        while let Ok(event) = self.events.recv_deadline(deadline) {
            self.act(|state| state.apply(event));
        }
    }

    pub fn read<R>(&mut self, read: impl FnOnce(&LibraryState) -> R) -> R {
        self.cx.update(|cx| read(self.state.read(cx)))
    }

    pub fn act(&mut self, change: impl FnOnce(&mut LibraryState)) {
        self.cx.update(|cx| {
            self.state.update(cx, |state, cx| {
                change(state);
                cx.notify();
            })
        });
        self.cx.run_until_parked();
    }

    pub fn press(&mut self, key: &str) {
        self.cx
            .update_window(self.window, |_, window, cx| window.press(key, cx))
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.click(id, cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Click the one thing called `label`, such as a line of a menu.
    pub fn click_labelled(&mut self, label: &str) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                let at = window.find_by_label(label).bounds().center();
                for event in [pressed_at(at), let_go_at(at)] {
                    window.dispatch_event(event, cx);
                }
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn shows_labelled(&mut self, label: &str) -> bool {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find_by_label(label).is_some()
            })
            .unwrap()
    }

    /// Press at a fraction of the way along something and move to another,
    /// without letting go.
    pub fn hold_along(&mut self, id: impl Into<ElementId>, from: f32, to: f32) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                let along = window.find(id).bounds();
                let at = |fraction: f32| {
                    // The far edge itself is already outside.
                    let across = (along.size.width * fraction).min(along.size.width - px(1.));
                    point(along.left() + across, along.center().y)
                };
                window.dispatch_event(pressed_at(at(from)), cx);
                for position in [at((from + to) / 2.), at(to), at(to)] {
                    window.dispatch_event(carried_to(position), cx);
                    window.render_frame(cx);
                }
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Rest the pointer a fraction of the way along something.
    pub fn point_along(&mut self, id: impl Into<ElementId>, fraction: f32) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                let along = window.find(id).bounds();
                let position = point(along.left() + along.size.width * fraction, along.center().y);
                let moved = MouseMoveEvent {
                    position,
                    ..Default::default()
                };
                window.dispatch_event(PlatformInput::MouseMove(moved), cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn scroll_down(&mut self, id: impl Into<ElementId>, by: Pixels) {
        let delta = ScrollDelta::Pixels(point(px(0.), -by));
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.scroll(id, delta, cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn right_click(&mut self, id: impl Into<ElementId>) {
        self.cx
            .update_window(self.window, |_, window, cx| window.right_click(id, cx))
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn type_words(&mut self, words: &str) {
        self.cx
            .update_window(self.window, |_, window, cx| window.input(words, cx))
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn drag(&mut self, from: impl Into<ElementId>, to: impl Into<ElementId>) {
        self.cx
            .update_window(self.window, |_, window, cx| window.drag_to(from, to, cx))
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Pick up what is at `from` and hold it over `to`, without letting go.
    pub fn carry(&mut self, from: impl Into<ElementId>, to: impl Into<ElementId>) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                let from = window.find(from).bounds().center();
                let to = window.find(to).bounds().center();
                window.dispatch_event(pressed_at(from), cx);
                // The first move picks it up; the next ones carry it.
                for position in [from + point(px(8.), px(8.)), to, to] {
                    window.dispatch_event(carried_to(position), cx);
                    window.render_frame(cx);
                }
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Hold what is carried over a point, without letting go.
    pub fn carry_to(&mut self, position: Point<Pixels>) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_event(carried_to(position), cx);
                window.render_frame(cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn let_go(&mut self) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.dispatch_event(let_go_at(window.mouse_position()), cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    /// Let the window's timers run on, a frame at a time.
    pub fn wait(&mut self, time: Duration) {
        const FRAME: Duration = Duration::from_millis(16);
        for _ in 0..time.as_millis() / FRAME.as_millis() {
            self.cx.advance_clock(FRAME);
            self.cx.run_until_parked();
            self.cx
                .update_window(self.window, |_, window, cx| window.render_frame(cx))
                .unwrap();
        }
    }

    /// Where something is drawn, if it is.
    pub fn bounds(&mut self, id: impl Into<ElementId>) -> Option<Bounds<Pixels>> {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find(id).map(|found| found.bounds())
            })
            .unwrap()
    }

    /// What something is called, for people who cannot see it.
    pub fn label(&mut self, id: impl Into<ElementId>) -> Option<String> {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                let found = window.try_find(id)?;
                found.label().map(str::to_string)
            })
            .unwrap()
    }

    pub fn clipboard_text(&mut self) -> Option<String> {
        self.cx
            .update(|cx| cx.read_from_clipboard())
            .and_then(|item| item.text())
    }

    /// Copy text as another app would.
    pub fn copy_elsewhere(&mut self, words: &str) {
        let item = ClipboardItem::new_string(words.into());
        self.cx.update(|cx| cx.write_to_clipboard(item));
    }

    pub fn can(&mut self, action: &dyn gpui_kit::Action) -> bool {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.is_action_available(action, cx)
            })
            .unwrap()
    }

    pub fn song(&mut self, title: &str) -> TrackId {
        self.read(|state| {
            state
                .tracks()
                .all()
                .iter()
                .find(|song| song.track.display_title() == title)
                .map(|song| song.track.id())
                .expect("no such song")
        })
    }

    /// Play a song from the list as the state has it.
    pub fn play(&mut self, title: &str) {
        let song = self.song(title);
        self.act(|state| state.play(song, 0.0, state.shown_order()));
        self.until_plays(title);
    }

    pub fn until_plays(&mut self, title: &str) {
        let song = self.song(title);
        self.until(|state| state.player().has_loaded(song) && state.player().is_playing());
    }

    /// Sort the open table by title, the first name in its second column.
    pub fn sort_by_title(&mut self) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.click_at(("col-header", 1usize), point(px(10.), px(18.)), cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    pub fn area(&mut self) -> Area {
        let state = self.state.clone();
        self.cx
            .update(|cx| state.read(cx).navigation().current().clone())
    }
}

fn pressed_at(position: Point<Pixels>) -> PlatformInput {
    PlatformInput::MouseDown(MouseDownEvent {
        position,
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    })
}

fn let_go_at(position: Point<Pixels>) -> PlatformInput {
    PlatformInput::MouseUp(MouseUpEvent {
        position,
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    })
}

fn carried_to(position: Point<Pixels>) -> PlatformInput {
    PlatformInput::MouseMove(MouseMoveEvent {
        position,
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    })
}

fn window_options(width: f32, height: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Default::default(),
            size: size(px(width), px(height)),
        })),
        focus: false,
        show: false,
        ..Default::default()
    }
}

fn finished<T: 'static>(task: gpui_kit::Task<T>) -> T {
    use std::future::Future as _;
    let mut task = std::pin::pin!(task);
    match task
        .as_mut()
        .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
    {
        std::task::Poll::Ready(output) => output,
        std::task::Poll::Pending => panic!("the window did not open"),
    }
}

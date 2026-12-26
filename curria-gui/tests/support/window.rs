//! The real main window on a made-up library, for pressing keys and clicking.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::TrackId;
use curria_gui::state::{Area, LibraryState};
use curria_gui::ui::MainWindow;
use curria_gui::ui::shortcuts;
use curria_gui::workers::Event;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, ElementId, Entity, HeadlessAppContext, WindowBounds,
    WindowOptions, point, px, size,
};

use super::{library_of, state_on};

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
        let (state, events) = state_on(&library);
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
            gpui_kit::open_window(window_options(), cx, move |window, cx| {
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

fn window_options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Default::default(),
            size: size(px(1280.), px(860.)),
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

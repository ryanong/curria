use std::path::PathBuf;

use anyhow::Result;
use curria::{Library, Paths};
use curria_gui::state::LibraryState;
use curria_gui::ui::MainWindow;
use curria_gui::workers::{Event, JobWorker, QueryWorker, UpdateTiming, UpdateWorker};
use gpui_kit::{App, AppContext as _, Bounds, WeakEntity, WindowBounds, WindowOptions, px, size};

/// `curria-gui [DB]`: open the library at DB, or the default library.
fn main() -> Result<()> {
    let paths = Paths::resolve(std::env::args_os().nth(1).map(PathBuf::from), None)?;
    let (events, inbox) = flume::unbounded();
    let queries = QueryWorker::spawn(Library::open(&paths)?, events.clone());
    let jobs = JobWorker::spawn(Library::open(&paths)?, events.clone());
    let updates = UpdateWorker::spawn(Library::open(&paths)?, events, UpdateTiming::default());

    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(move |cx| {
        gpui_kit::init(cx);
        let state = cx.new(|_| LibraryState::new(queries, jobs, updates));
        forward_events(inbox, state.downgrade(), cx);
        gpui_kit::open_window(window_options(cx), cx, |window, cx| {
            cx.new(|cx| MainWindow::new(state, window, cx))
        })
        .expect("failed to open the main window");
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.activate(true);
    });
    Ok(())
}

/// Apply each worker event to the state on the UI thread, redrawing after.
fn forward_events(inbox: flume::Receiver<Event>, state: WeakEntity<LibraryState>, cx: &mut App) {
    cx.spawn(async move |cx| {
        while let Ok(event) = inbox.recv_async().await {
            let applied = state.update(cx, |state, cx| {
                state.apply(event);
                cx.notify();
            });
            if applied.is_err() {
                return;
            }
        }
    })
    .detach();
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1200.), px(800.)),
            cx,
        ))),
        ..WindowOptions::default()
    }
}

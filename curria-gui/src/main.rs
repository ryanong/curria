use std::path::PathBuf;
use std::time::Instant;

use anyhow::Result;
use curria::{Library, Paths};
use curria_gui::look::SMALLEST_WINDOW;
use curria_gui::media::{NowPlayingPublisher, SystemMedia};
use curria_gui::state::LibraryState;
use curria_gui::ui::MainWindow;
use curria_gui::workers::{
    Event, GenreWriteWorker, JobWorker, ModelDownloadWorker, PlaybackWorker, QueryWorker,
    UpdateTiming, UpdateWorker,
};
use gpui_kit::{
    App, AppContext as _, Bounds, Entity, WeakEntity, WindowBounds, WindowOptions, px, size,
};

/// Hidden songs' results from older versions are deleted without holding
/// up the window. A failure only leaves them for the next launch.
fn clean_hidden_results_in_background(library: Library) {
    std::thread::Builder::new()
        .name("curria-clean-hidden".into())
        .spawn(move || {
            if let Err(error) = library.clean_hidden_results().run() {
                eprintln!("Could not clean up hidden songs' old results: {error:#}");
            }
        })
        .expect("failed to spawn the cleanup");
}

/// `curria-gui [DB]`: open the library at DB, or the default library.
fn main() -> Result<()> {
    let paths = Paths::resolve(std::env::args_os().nth(1).map(PathBuf::from), None)?;
    let (events, inbox) = flume::unbounded();
    let queries = QueryWorker::spawn(Library::open(&paths)?, events.clone());
    let jobs = JobWorker::spawn(Library::open(&paths)?, events.clone());
    let updates = UpdateWorker::spawn(
        Library::open(&paths)?,
        events.clone(),
        UpdateTiming::default(),
    );
    let genre_writes = GenreWriteWorker::spawn(Library::open(&paths)?, events.clone());
    clean_hidden_results_in_background(Library::open(&paths)?);
    let chosen_output = curria::infra::config::load(&paths.config)?.sound.output;
    let playback = PlaybackWorker::spawn(events.clone(), chosen_output);
    let model_files = ModelDownloadWorker::spawn(events.clone());
    let now_playing = NowPlayingPublisher::new(SystemMedia::new(events));

    gpui_kit::application()
        .with_assets(curria_gui::ui::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            curria_gui::ui::dress(cx).expect("failed to load the fonts");
            curria_gui::ui::shortcuts::install(cx);
            let sidebar_file = paths.db.with_extension("sidebar-collapsed");
            let state = cx.new(|_| {
                let mut state =
                    LibraryState::new(queries, jobs, updates, genre_writes, playback, model_files);
                state.remember_sidebar_in(sidebar_file);
                state.keep_settings_in(paths.config.clone());
                state.get_models();
                state
            });
            forward_events(inbox, state.downgrade(), now_playing, cx);
            leave_at_once_on_quit(state.clone(), cx);
            open_main_window(state, cx);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            cx.activate(true);
        });
    Ok(())
}

/// End the process without the usual teardown. A normal exit takes ONNX Runtime
/// down while a worker may still be loading a model with it, which crashes.
/// Workers are cut off, and SQLite rolls back whatever they had not committed.
///
/// Holds on to `state` until then: dropping it waits for the query worker.
fn leave_at_once_on_quit(state: Entity<LibraryState>, cx: &mut App) {
    cx.on_app_quit(move |_| {
        let state = state.clone();
        async move {
            let _kept_until_exit = state;
            // SAFETY: `_exit` takes no pointers and does not return.
            unsafe { libc::_exit(0) }
        }
    })
    .detach();
}

/// Apply each worker event to the state on the UI thread, redrawing after,
/// and keep the system's Now Playing up to date.
fn forward_events(
    inbox: flume::Receiver<Event>,
    state: WeakEntity<LibraryState>,
    mut now_playing: NowPlayingPublisher<SystemMedia>,
    cx: &mut App,
) {
    cx.spawn(async move |cx| {
        while let Ok(event) = inbox.recv_async().await {
            let applied = state.update(cx, |state, cx| {
                state.apply(event);
                now_playing.follow(state.now_playing(), Instant::now());
                cx.notify();
            });
            if applied.is_err() {
                return;
            }
        }
    })
    .detach();
}

fn open_main_window(state: Entity<LibraryState>, cx: &mut App) {
    let opening = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
        cx.new(|cx| MainWindow::new(state, window, cx))
    });
    cx.spawn(async move |_| {
        opening.await.expect("failed to open the main window");
    })
    .detach();
}

fn window_options(cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1280.), px(860.)),
            cx,
        ))),
        window_min_size: Some(size(px(SMALLEST_WINDOW.0), px(SMALLEST_WINDOW.1))),
        ..WindowOptions::default()
    }
}

//! The app-wide keys, pressed on the real main window. GPUI's macOS platform
//! runs only on the main thread, which the usual test harness does not use.

mod support;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use curria::catalog::TrackId;
use curria_gui::state::{Answer, Area, LibraryState, NextStep, TagTab};
use curria_gui::ui::MainWindow;
use curria_gui::ui::shortcuts::{self, PlayOrPause};
use curria_gui::workers::Event;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, HeadlessAppContext, WindowBounds,
    WindowOptions, point, px, size,
};
use support::{TAG, library_of, library_suggesting, library_with_yes, state_on};

struct Ui {
    cx: HeadlessAppContext,
    state: Entity<LibraryState>,
    events: flume::Receiver<Event>,
    window: AnyWindowHandle,
}

impl Ui {
    fn with_songs(name: &str, songs: &[&str]) -> Self {
        Self::on(library_of(name, songs))
    }

    fn on(library: PathBuf) -> Self {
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

    fn until(&mut self, reached: impl Fn(&LibraryState) -> bool) {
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
    fn settle(&mut self) {
        let deadline = Instant::now() + Duration::from_millis(300);
        while let Ok(event) = self.events.recv_deadline(deadline) {
            self.act(|state| state.apply(event));
        }
    }

    fn read<R>(&mut self, read: impl FnOnce(&LibraryState) -> R) -> R {
        self.cx.update(|cx| read(self.state.read(cx)))
    }

    fn act(&mut self, change: impl FnOnce(&mut LibraryState)) {
        self.cx.update(|cx| {
            self.state.update(cx, |state, cx| {
                change(state);
                cx.notify();
            })
        });
        self.cx.run_until_parked();
    }

    fn press(&mut self, key: &str) {
        self.cx
            .update_window(self.window, |_, window, cx| window.press(key, cx))
            .unwrap();
        self.cx.run_until_parked();
    }

    fn click(&mut self, id: &'static str) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.click(id, cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn can(&mut self, action: &dyn gpui_kit::Action) -> bool {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.is_action_available(action, cx)
            })
            .unwrap()
    }

    fn song(&mut self, title: &str) -> TrackId {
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
    fn play(&mut self, title: &str) {
        let song = self.song(title);
        self.act(|state| state.play(song, 0.0, state.shown_order()));
        self.until_plays(title);
    }

    fn until_plays(&mut self, title: &str) {
        let song = self.song(title);
        self.until(|state| state.player().has_loaded(song) && state.player().is_playing());
    }

    /// Sort the open table by title, the first name in its second column.
    fn sort_by_title(&mut self) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.click_at(("col-header", 1usize), point(px(10.), px(18.)), cx);
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn area(&mut self) -> Area {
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

// ── Playback ────────────────────────────────────────────────────────────

fn space_pauses_the_song_playing_in_the_library() {
    let mut ui = Ui::with_songs("space", &["a"]);
    ui.play("a");

    ui.press("space");

    ui.until(|state| !state.player().is_playing());
}

fn the_right_arrow_jumps_ten_seconds_forward() {
    let mut ui = Ui::with_songs("right", &["a"]);
    ui.play("a");

    ui.press("right");

    ui.until(|state| state.player().loaded().unwrap().position_secs > 9.9);
}

fn command_right_plays_the_next_song_in_the_list() {
    let mut ui = Ui::with_songs("next", &["a", "b"]);
    ui.play("a");
    let b = ui.song("b");

    ui.press("cmd-right");

    ui.until(|state| state.player().has_loaded(b));
}

fn command_right_on_sources_plays_the_next_song_of_the_library() {
    let mut ui = Ui::with_songs("next-on-sources", &["a", "b"]);
    ui.play("a");
    ui.press("cmd-5");

    ui.press("cmd-right");

    ui.until_plays("b");
}

fn command_left_follows_the_order_the_library_is_sorted_in() {
    let mut ui = Ui::with_songs("next-sorted", &["b", "c", "a"]);
    let b = ui.song("b");
    ui.sort_by_title();
    ui.act(|state| state.select_song(b));
    ui.press("enter");
    ui.until_plays("b");

    ui.press("cmd-left");

    ui.until_plays("a");
}

fn command_right_in_suggestions_plays_the_next_suggestion() {
    let mut ui = Ui::on(library_suggesting("next-suggested", &["a", "b"]));
    ui.act(|state| state.open_suggestions_of(TAG.into()));
    ui.press("down");
    ui.press("enter");
    ui.until_plays("a");

    ui.press("cmd-right");

    ui.until_plays("b");
}

fn command_right_on_new_songs_opens_the_next_new_song() {
    let mut ui = Ui::with_songs("next-new", &["older", "newer"]);
    ui.until(|state| state.new_songs().open().is_some());
    ui.press("cmd-2");

    ui.press("cmd-right");

    ui.until_plays("older");
    let open = ui.read(|state| state.new_songs().open().unwrap().id());
    assert_eq!(open, ui.song("older"));
}

fn a_space_typed_in_search_leaves_playback_alone() {
    let mut ui = Ui::with_songs("typing", &["a"]);
    ui.play("a");
    ui.press("cmd-f");

    ui.press("space");
    ui.settle();

    assert!(ui.read(|state| state.player().is_playing()));
}

fn playback_cannot_run_with_no_song_loaded() {
    let mut ui = Ui::with_songs("nothing", &["a"]);

    assert!(!ui.can(&PlayOrPause));
}

// ── Areas ───────────────────────────────────────────────────────────────

fn command_numbers_open_each_area() {
    let mut ui = Ui::with_songs("areas", &["a"]);
    let keys = [
        ("cmd-5", Area::Sources),
        ("cmd-2", Area::NewSongs),
        ("cmd-3", Area::Tags),
        ("cmd-4", Area::Sounds),
        ("cmd-1", Area::Library),
    ];

    for (key, area) in keys {
        ui.press(key);
        assert_eq!(ui.area(), area, "{key}");
    }
}

fn command_5_opens_sources_while_typing() {
    let mut ui = Ui::with_songs("typing-sources", &["a"]);
    ui.press("cmd-f");

    ui.press("cmd-5");

    assert_eq!(ui.area(), Area::Sources);
}

fn command_f_on_sources_opens_the_library_and_types_in_search() {
    let mut ui = Ui::with_songs("find", &["a"]);
    ui.play("a");
    ui.press("cmd-5");

    ui.press("cmd-f");
    ui.press("space");
    ui.settle();

    assert_eq!(ui.area(), Area::Library);
    assert!(ui.read(|state| state.player().is_playing()));
}

// ── File ────────────────────────────────────────────────────────────────

fn command_n_creates_a_set() {
    let mut ui = Ui::with_songs("new-set", &["a"]);
    ui.until(|state| state.set_panel().entries().len() == 1);

    ui.press("cmd-n");

    ui.until(|state| state.set_panel().entries().len() == 2);
}

fn shift_command_n_starts_a_new_tag() {
    let mut ui = Ui::with_songs("new-tag", &["a"]);

    ui.press("shift-cmd-n");

    assert_eq!(ui.area(), Area::Tags);
    assert!(ui.read(|state| state.tag_draft().is_some()));
}

fn command_r_updates_the_library() {
    let mut ui = Ui::with_songs("update", &["a"]);

    ui.press("cmd-r");

    assert!(ui.read(|state| state.running_job().is_some()));
}

// ── Answering suggestions ───────────────────────────────────────────────

fn key_1_answers_the_selected_suggestion_and_plays_the_next() {
    let mut ui = Ui::on(library_suggesting("answer-key", &["a", "b"]));
    let a = ui.song("a");
    ui.act(|state| state.open_suggestions_of(TAG.into()));
    ui.press("down");

    ui.press("1");

    ui.until_plays("b");
    let answer = ui.read(|state| state.answer_in_open_tag(a));
    assert_eq!(answer, Some(Answer::Yes));
}

fn a_number_typed_in_the_tags_new_name_answers_nothing() {
    let mut ui = Ui::on(library_suggesting("answer-typing", &["a", "b"]));
    let a = ui.song("a");
    ui.act(|state| state.open_suggestions_of(TAG.into()));
    ui.press("down");
    ui.click("rename-tag");

    ui.press("1");

    assert_eq!(ui.read(|state| state.answer_in_open_tag(a)), None);
}

fn a_number_on_the_songs_tab_answers_nothing() {
    let mut ui = Ui::on(library_suggesting("answer-songs-tab", &["a"]));
    let example = ui.song("example");
    ui.act(|state| state.open_area(Area::PersonalTag(TAG.into())));
    ui.press("down");

    ui.press("3");

    let answer = ui.read(|state| state.answer_in_open_tag(example));
    assert_eq!(answer, Some(Answer::Yes));
}

fn the_answer_songs_step_opens_the_tag_on_suggestions() {
    let songs: Vec<String> = (0..60).map(|nth| format!("song {nth}")).collect();
    let songs: Vec<&str> = songs.iter().map(String::as_str).collect();
    let mut ui = Ui::on(library_with_yes("answer-step", &songs));
    ui.until(|state| {
        state
            .tag_standings()
            .iter()
            .any(|tag| tag.next_step == NextStep::AnswerSongs)
    });
    ui.press("cmd-3");

    ui.click("next-LYRICAL");

    assert_eq!(ui.area(), Area::PersonalTag(TAG.into()));
    assert_eq!(ui.read(LibraryState::tag_tab), TagTab::Suggestions);
}

// ── Song lists and Esc ──────────────────────────────────────────────────

fn down_then_return_plays_the_selected_song() {
    let mut ui = Ui::with_songs("list", &["a"]);
    let first = ui.read(|state| state.songs_in_open_area()[0].track.id());

    ui.press("down");
    ui.press("enter");

    ui.until(|state| state.player().has_loaded(first));
}

fn escape_clears_the_selection_in_the_library() {
    let mut ui = Ui::with_songs("deselect", &["a"]);
    ui.press("down");

    ui.press("escape");

    assert_eq!(ui.read(LibraryState::selected_id), None);
}

fn escape_gives_up_a_new_tag_with_no_answers() {
    let mut ui = Ui::with_songs("leave-tag", &["a"]);
    ui.press("shift-cmd-n");

    ui.press("escape");

    assert!(ui.read(|state| state.tag_draft().is_none()));
}

#[cfg(target_os = "macos")]
fn main() {
    let cases: [(&str, fn()); 22] = [
        (
            "space_pauses_the_song_playing_in_the_library",
            space_pauses_the_song_playing_in_the_library,
        ),
        (
            "the_right_arrow_jumps_ten_seconds_forward",
            the_right_arrow_jumps_ten_seconds_forward,
        ),
        (
            "command_right_plays_the_next_song_in_the_list",
            command_right_plays_the_next_song_in_the_list,
        ),
        (
            "command_right_on_sources_plays_the_next_song_of_the_library",
            command_right_on_sources_plays_the_next_song_of_the_library,
        ),
        (
            "command_left_follows_the_order_the_library_is_sorted_in",
            command_left_follows_the_order_the_library_is_sorted_in,
        ),
        (
            "command_right_in_suggestions_plays_the_next_suggestion",
            command_right_in_suggestions_plays_the_next_suggestion,
        ),
        (
            "command_right_on_new_songs_opens_the_next_new_song",
            command_right_on_new_songs_opens_the_next_new_song,
        ),
        (
            "a_space_typed_in_search_leaves_playback_alone",
            a_space_typed_in_search_leaves_playback_alone,
        ),
        (
            "playback_cannot_run_with_no_song_loaded",
            playback_cannot_run_with_no_song_loaded,
        ),
        (
            "command_numbers_open_each_area",
            command_numbers_open_each_area,
        ),
        (
            "command_5_opens_sources_while_typing",
            command_5_opens_sources_while_typing,
        ),
        (
            "command_f_on_sources_opens_the_library_and_types_in_search",
            command_f_on_sources_opens_the_library_and_types_in_search,
        ),
        ("command_n_creates_a_set", command_n_creates_a_set),
        (
            "shift_command_n_starts_a_new_tag",
            shift_command_n_starts_a_new_tag,
        ),
        (
            "command_r_updates_the_library",
            command_r_updates_the_library,
        ),
        (
            "key_1_answers_the_selected_suggestion_and_plays_the_next",
            key_1_answers_the_selected_suggestion_and_plays_the_next,
        ),
        (
            "a_number_typed_in_the_tags_new_name_answers_nothing",
            a_number_typed_in_the_tags_new_name_answers_nothing,
        ),
        (
            "a_number_on_the_songs_tab_answers_nothing",
            a_number_on_the_songs_tab_answers_nothing,
        ),
        (
            "the_answer_songs_step_opens_the_tag_on_suggestions",
            the_answer_songs_step_opens_the_tag_on_suggestions,
        ),
        (
            "down_then_return_plays_the_selected_song",
            down_then_return_plays_the_selected_song,
        ),
        (
            "escape_clears_the_selection_in_the_library",
            escape_clears_the_selection_in_the_library,
        ),
        (
            "escape_gives_up_a_new_tag_with_no_answers",
            escape_gives_up_a_new_tag_with_no_answers,
        ),
    ];
    for (name, case) in cases {
        case();
        println!("{name} ... ok");
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {}

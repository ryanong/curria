//! Render the main window offscreen to a PNG, for comparing with the design.
//!
//! `cargo run -p curria-gui --example screenshot -- LIBRARY.db OUT.png [WIDTH HEIGHT [WORDS…]]`
//!
//! WORDS: `intensity=LEVEL`, from 1 to 10, which also selects the
//! first song of the set's second section, or of the set when that is empty; `library`, which then goes back
//! to Library; `whole`, which selects the same song and chooses Whole library
//! beside the open set; `before`, which chooses Before this song instead;
//! `choices`, which opens the menu of what to list beside a set;
//! `filter=NAME`, which opens that filter's menu (Key, BPM, Intensity, Length,
//! Tags or More); `key=8A` or `key=blends`, `bpm=95-105` or `bpm=close`,
//! `length=under4`, `4to7` or `over7`, `personal=TAG`, `sound=TAG` and
//! `notinset`, which set filters; `sort=COLUMN`, which sorts the songs beside a
//! set;
//! `menu`, which opens the
//! Sets menu; `sounds`, which opens the page for a new sound tag;
//! `importsounds`, which opens the last step of the import review;
//! `describe=PHRASE`, which lists the songs for it on either; `keepline`,
//! which then makes the sound tag, and `nearmisses`, which opens its
//! Suggestions; `adjust`, which shows the line of the open sound tag;
//! `line=N`, which puts the line below the Nth song;
//! `collapsed`, which collapses the sidebar; `folder=NAME`, which shows that
//! folder of sets on its own; `find=WORDS`, which finds sets and tags by name
//! (the box itself stays empty); `select`, which selects the
//! first song in Library, or the first sound result of a search; `tag`, which opens the first personal tag with its
//! first song selected; `suggestions`, which opens that tag's Suggestions, or
//! those of another with `suggestions=TAG`; `tags`, which opens the Personal tags overview;
//! with `ignored`, its ignored genres unfolded; `rename` or `delete`, which
//! start that for the first personal tag;
//! `soundtag`, which opens the first saved sound tag, and `soundsuggestions`,
//! which opens its Suggestions;
//! `new`, which opens New songs; `import`, which opens the import review
//! (with `genres`, on its second page); `point`, which points at the
//! middle of the set's second section's first song; `point=ID@FRACTION`, which
//! points that far along a graph, such as `player-shape@0.75`; `set`, which opens the
//! open set; `analyzeagain` or `listenagain`, which open that
//! confirmation in Settings; `updating`, which shows a made-up update
//! partway through listening, with its time left; `added`, which adds the
//! first song shown to the latest set, for the message about it; `menu=N`,
//! which opens the selected song's menu at its Nth entry that is not disabled,
//! so with `select` and a song that says its artist and album, `menu=4`,
//! `menu=5` and `menu=6` show the side menus; `carry`, which holds
//! the first song shown over the first set in the sidebar; `artist=NAME` or
//! `album=TITLE`, which narrows the Library to that artist or album; `tempo`,
//! which starts setting the selected song's tempo, and `tempo=TYPED`, which
//! types that and presses Return; `original`, which then takes it back; `play`,
//! which plays the first song shown from a quarter in, without a sound;
//! `playopen`, which plays a song in the open set so, or with `new` the open
//! new song; `silent`,
//! which shows the volume at nothing; `outputs`, which opens the player's
//! menu of outputs; `keys=musical` or `keys=both`, which writes song keys so;
//! `down=POINTS`, which scrolls the middle of the window down that far.
//!
//! Opens LIBRARY.db, so run it on a copy: it may create a set.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context as _, Result};
use curria::UpdateStep;
use curria::catalog::{TrackId, TrackTags};
use curria::features::MusicalKey;
use curria::infra::config::{KeyNotation, SoundConfig, Volume};
use curria::sets::{IntensityLevel, Set};
use curria::{Config, DownloadProgress, Library, SongTarget};
use curria_gui::state::{
    Area, BpmChoice, BpmRange, Confirming, KeyFilter, LengthFilter, LibraryState, RunningJob,
    Scope, TagTab, WhatNext,
};
use curria_gui::track_column::TrackColumn;
use curria_gui::ui::MainWindow;
use curria_gui::workers::{
    Event, GenreWriteWorker, JobId, JobKind, JobUpdate, JobWorker, ModelDownloadWorker,
    PlaybackWorker, QueryWorker, UpdateTiming, UpdateWorker,
};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, HeadlessAppContext, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, PlatformInput, Point, ScrollDelta, ScrollEvent, SharedString, Window,
    WindowBounds, WindowOptions, point, px, size,
};

/// How long the workers get to answer before the picture is taken.
const SETTLE: Duration = Duration::from_secs(4);

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let db = PathBuf::from(args.first().context("give a library")?);
    let out = PathBuf::from(args.get(1).context("give a PNG to write")?);
    let width: f32 = args.get(2).map_or(Ok(1280.0), |w| w.parse())?;
    let height: f32 = args.get(3).map_or(Ok(860.0), |h| h.parse())?;
    let words = args.get(4..).unwrap_or_default();
    let intensity_level = words
        .iter()
        .find_map(|word| word.strip_prefix("intensity="))
        .map(|level| level.parse().ok().and_then(IntensityLevel::new))
        .map(|level| level.context("give an intensity from 1 to 10"))
        .transpose()?;
    let open = || Library::open_with(&db, Config::default());

    let (events, inbox) = flume::unbounded();
    let queries = QueryWorker::spawn(open()?, events.clone());
    let jobs = JobWorker::spawn(open()?, events.clone());
    let updates = UpdateWorker::spawn(open()?, events.clone(), UpdateTiming::default());
    let genre_writes = GenreWriteWorker::spawn(open()?, events.clone());
    let playback = PlaybackWorker::spawn(
        events.clone(),
        SoundConfig {
            volume: Volume::from(0),
            ..SoundConfig::default()
        },
    );
    // Never asked to download: `models` and `modelfail` show a made-up download.
    let model_files = ModelDownloadWorker::spawn(events);

    let mut cx = HeadlessAppContext::with_platform(
        gpui_kit::platform::current_platform(true).text_system(),
        std::sync::Arc::new(curria_gui::ui::Assets),
        gpui_kit::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        gpui_kit::init(cx);
        curria_gui::ui::dress(cx).expect("failed to load the fonts");
    });
    let state = cx.update(|cx| {
        cx.new(|_| LibraryState::new(queries, jobs, updates, genre_writes, playback, model_files))
    });
    let opening = cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds {
                origin: Default::default(),
                size: size(px(width), px(height)),
            })),
            focus: false,
            show: false,
            ..Default::default()
        };
        let state = state.clone();
        gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| MainWindow::new(state, window, cx))
        })
    });
    cx.run_until_parked();
    let (handle, _) = finished(opening)?;

    let settle = |cx: &mut HeadlessAppContext| {
        let deadline = Instant::now() + SETTLE;
        while Instant::now() < deadline {
            while let Ok(event) = inbox.try_recv() {
                cx.update(|cx| {
                    state.update(cx, |state, cx| {
                        state.apply(event);
                        cx.notify();
                    })
                });
            }
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    settle(&mut cx);
    if let Some(name) = words.iter().find_map(|word| word.strip_prefix("keys=")) {
        let notation = KeyNotation::ALL
            .into_iter()
            .find(|notation| notation.name() == name)
            .expect("no such notation");
        // A config file beside the library copy, never the user's own.
        let config_file = db.with_extension("keys.toml");
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.keep_settings_in(config_file);
                state.choose_key_notation(notation);
                cx.notify();
            })
        });
    }
    let has = |word: &str| words.iter().any(|given| given == word);
    let act = |cx: &mut HeadlessAppContext, change: &dyn Fn(&mut LibraryState)| {
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                change(state);
                cx.notify();
            })
        });
        settle(cx);
    };
    if has("collapsed") {
        act(&mut cx, &|state| state.collapse_or_expand_sidebar());
    }
    if has("tag") {
        act(&mut cx, &|state| {
            let tag = state
                .tag_colours()
                .names()
                .first()
                .cloned()
                .expect("no tag");
            state.open_area(Area::PersonalTag(tag));
        });
    }
    let suggestions_of = words
        .iter()
        .find_map(|word| word.strip_prefix("suggestions="));
    if has("suggestions") || suggestions_of.is_some() {
        act(&mut cx, &|state| {
            let first = state.tag_colours().names().first().cloned();
            let tag = suggestions_of.map(str::to_string).or(first);
            state.open_suggestions_of(tag.expect("no tag"));
        });
    }
    if has("soundtag") || has("soundsuggestions") {
        act(&mut cx, &|state| {
            let term = state.saved_sound_tags().first().cloned();
            state.open_area(Area::SoundTag(term.expect("no sound tag")));
            if has("soundsuggestions") {
                state.open_tag_tab(TagTab::Suggestions);
            }
        });
    }
    if has("sounds") {
        act(&mut cx, &|state| state.open_area(Area::Sounds));
    }
    if has("tags") {
        act(&mut cx, &|state| state.open_area(Area::Tags));
    }
    if has("ignored") {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("ignored-genres", cx);
        })?;
        settle(&mut cx);
    }
    if has("rename") || has("delete") {
        act(&mut cx, &|state| {
            let tag = state.tag_colours().names().first().cloned();
            let tag = tag.expect("no tag");
            if has("rename") {
                state.start_renaming_tag(tag);
            } else {
                state.ask_to_delete_tag(tag);
            }
        });
    }
    if has("import") {
        act(&mut cx, &|state| state.open_import_review());
        if has("genres") {
            act(&mut cx, &|state| {
                state.change_import_review(|review| review.next())
            });
        }
    }
    if has("importsounds") {
        act(&mut cx, &|state| state.open_import_review());
        act(&mut cx, &|state| {
            for _ in 0..2 {
                state.change_import_review(|review| review.next());
            }
        });
    }
    let described = words.iter().find_map(|word| word.strip_prefix("describe="));
    if let Some(phrase) = described {
        act(&mut cx, &|state| state.find_sound(phrase));
    }
    if has("keepline") {
        act(&mut cx, &|state| state.keep_sound_line());
    }
    if has("nearmisses") {
        act(&mut cx, &|state| state.open_tag_tab(TagTab::Suggestions));
    }
    if has("adjust") {
        act(&mut cx, &|state| state.adjust_sound());
    }
    let line_below = words.iter().find_map(|word| word.strip_prefix("line="));
    if let Some(nth) = line_below {
        let nth: usize = nth.parse().context("give a number of songs for line=")?;
        act(&mut cx, &|state| state.move_sound_line_below(nth));
    }
    if has("models") || has("modelfail") {
        act(&mut cx, &|state| {
            for event in made_up_download(has("modelfail")) {
                state.apply(event);
            }
            state.open_area(Area::Models);
        });
    }
    if has("settings") {
        act(&mut cx, &|state| state.open_area(Area::Settings));
    }
    if has("hidden") {
        act(&mut cx, &|state| state.open_area(Area::HiddenSongs));
    }
    if has("analyzeagain") {
        act(&mut cx, &|state| {
            let songs = state.tracks().len();
            state.ask_to(Confirming::AnalyzeAgain { songs })
        });
    }
    if has("listenagain") {
        act(&mut cx, &|state| {
            let songs = state.tracks().len();
            state.ask_to(Confirming::ListenAgain { songs })
        });
    }
    if has("updating") {
        act(&mut cx, &|state| state.show_made_up_job(made_up_update()));
    }
    if has("sources") {
        act(&mut cx, &|state| state.open_area(Area::Sources));
    }
    if has("new") {
        act(&mut cx, &|state| state.open_area(Area::NewSongs));
    }
    if has("set") {
        act(&mut cx, &|state| {
            let set = state.set_panel().set().expect("no set").id;
            state.open_area(Area::Set(set));
        });
    }
    if words.iter().any(|word| word == "menu") {
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.open_or_close_set_menu();
                cx.notify();
            })
        });
        cx.run_until_parked();
    }
    if intensity_level.is_some() {
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                let set = state.set_panel().set().expect("no set");
                let song = middle_song(set);
                state.select_set_song(song);
                state.change_filters(|filters| filters.intensity = intensity_level);
                cx.notify();
            })
        });
        settle(&mut cx);
    }
    let what_next = match (has("whole"), has("before")) {
        (true, _) => Some(WhatNext::WholeLibrary),
        (_, true) => Some(WhatNext::Before),
        _ => None,
    };
    if let Some(what_next) = what_next {
        act(&mut cx, &|state| {
            let set = state.set_panel().set().expect("no set");
            let (set, song) = (set.id, middle_song(set));
            state.open_area(Area::Set(set));
            state.select_set_song(song);
            state.choose_what_next(what_next);
        });
    }
    if has("choices") {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("what-next", cx);
        })?;
        settle(&mut cx);
    }
    if has("library") {
        act(&mut cx, &|state| state.open_area(Area::Library));
    }
    // `search=sunday drums` searches; `scope=name` or `scope=feel` chooses
    // what it shows. The box itself stays empty.
    let given = |key: &str| {
        words
            .iter()
            .find_map(|word| word.strip_prefix(key).map(str::to_string))
    };
    if let Some(name) = given("artist=") {
        act(&mut cx, &|state| {
            let song = song_saying(state, |tags| tags.artist.as_deref() == Some(&name));
            state.go_to(state.artist_of(song).expect("no artist"), song);
        });
    }
    if let Some(title) = given("album=") {
        act(&mut cx, &|state| {
            let song = song_saying(state, |tags| tags.album.as_deref() == Some(&title));
            state.go_to(state.album_of(song).expect("no album"), song);
        });
    }
    if let Some(query) = given("search=") {
        act(&mut cx, &|state| state.search_for(query.clone()));
    }
    if let Some(scope) = given("scope=") {
        act(&mut cx, &|state| {
            state.choose_scope(match scope.as_str() {
                "name" => Scope::Name,
                "feel" => Scope::Feel,
                _ => Scope::All,
            })
        });
    }
    if let Some(name) = given("folder=") {
        act(&mut cx, &|state| {
            let folder = state.set_folders().iter().find(|f| f.name == name);
            state.open_folder(folder.expect("no such folder").id);
        });
    }
    if let Some(words) = given("find=") {
        act(&mut cx, &|state| state.find_in_sidebar(words.clone()));
    }
    act(&mut cx, &|state| set_filters(state, words));
    if let Some(name) = given("filter=") {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click(SharedString::from(format!("filter-{name}")), cx);
        })?;
        settle(&mut cx);
    }
    if has("select") || has("tag") {
        act(&mut cx, &|state| {
            let first = state
                .songs_in_open_area()
                .first()
                .map(|song| song.track.id());
            state.select_song(first.expect("no song"));
        });
    }
    if has("added") {
        // A set, as adding to a tag would write genres into the song files.
        act(&mut cx, &|state| {
            let song = state.shown_tracks()[0].track.id();
            let set = state.set_entries().last().expect("no set").id;
            state.add_song(song, SongTarget::Set(set));
        });
        // The message slides in, by the clock of the frames drawn.
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))?;
        std::thread::sleep(Duration::from_secs(1));
        cx.advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
    }
    if let Some(entry) = given("menu=") {
        press(&mut cx, handle, "shift-f10")?;
        settle(&mut cx);
        for _ in 0..entry.parse::<usize>().context("menu=N takes a number")? {
            press(&mut cx, handle, "down")?;
        }
        press(&mut cx, handle, "right")?;
        settle(&mut cx);
    }
    if has("carry") {
        let (song, set) = cx.read_entity(&state, |state, _| {
            let song = state.shown_tracks()[0].track.id();
            (song, state.set_entries()[0].id)
        });
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let from = window.find(("song", song.0 as u64)).bounds().center();
            let set = SharedString::from(format!("sidebar-{:?}", Area::Set(set)));
            let to = window.find(set).bounds().center();
            carry(from, to, window, cx);
        })?;
        cx.run_until_parked();
    }
    if has("silent") {
        act(&mut cx, &|state| state.change_volume(Volume::from(0)));
    }
    if has("play") {
        act(&mut cx, &|state| {
            let first = state
                .songs_in_open_area()
                .first()
                .map(|song| song.track.id());
            state.play(first.expect("no song"), 0.25, state.shown_order());
        });
    }
    if has("playopen") {
        act(&mut cx, &|state| {
            let (song, list) = if has("new") {
                let open = state.new_songs().open().expect("no new song").id();
                (open, state.shown_order())
            } else {
                let set = state.set_panel().set().expect("no set");
                (middle_song(set), state.set_order())
            };
            state.play(song, 0.25, list);
        });
    }
    if has("outputs") {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("choose-output", cx);
        })?;
        settle(&mut cx);
    }
    let typed_tempo = given("tempo=");
    if has("tempo") || typed_tempo.is_some() {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("set-tempo", cx);
        })?;
        cx.run_until_parked();
    }
    if let Some(typed) = typed_tempo {
        cx.update_window(handle, |_, window, cx| window.input(&typed, cx))?;
        press(&mut cx, handle, "enter")?;
        settle(&mut cx);
    }
    if has("original") {
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            window.click("use-original-tempo", cx);
        })?;
        settle(&mut cx);
    }
    if has("point") {
        let song = cx.read_entity(&state, |state, _| {
            middle_song(state.set_panel().set().expect("no set"))
        });
        point_along(&mut cx, handle, format!("bar-{}", song.0), 0.5)?;
    }
    if let Some(place) = given("point=") {
        let (graph, fraction) = place.split_once('@').context("give point=ID@FRACTION")?;
        point_along(&mut cx, handle, graph.into(), fraction.parse()?)?;
    }
    if let Some(points) = given("down=") {
        let points: f32 = points.parse().context("down= takes a number")?;
        cx.update_window(handle, |_, window, cx| {
            window.render_frame(cx);
            let wheel = ScrollEvent {
                position: point(px(width / 2.), px(height / 2.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(-points))),
                ..Default::default()
            };
            window.dispatch_event(PlatformInput::Scroll(wheel), cx);
        })?;
        cx.run_until_parked();
    }
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))?;
    cx.capture_screenshot(handle)?.save(&out)?;
    println!("wrote {}", out.display());
    Ok(())
}

/// The filters and sorting that `words` ask for.
fn set_filters(state: &mut LibraryState, words: &[String]) {
    for word in words {
        let (name, value) = word.split_once('=').unwrap_or((word, ""));
        state.change_filters(|filters| match (name, value) {
            ("key", "blends") => filters.key = KeyFilter::Blends,
            ("key", key) => {
                filters.key = KeyFilter::Is(MusicalKey::read(key).expect("no such key"))
            }
            ("bpm", "close") => filters.bpm.choose(BpmChoice::Close),
            ("bpm", range) => {
                let (from, to) = range.split_once('-').expect("give bpm=FROM-TO");
                let range = BpmRange::new(from.parse().ok(), to.parse().ok());
                filters.bpm.choose(BpmChoice::Within(range))
            }
            ("length", length) => filters.length = Some(length_called(length)),
            ("personal", tag) => filters.tags.choose_personal(tag),
            ("sound", term) => filters.tags.choose_sound(term),
            ("notinset", _) => filters.not_in_a_set = true,
            _ => {}
        });
        if name == "sort" {
            let columns = [
                TrackColumn::Title,
                TrackColumn::Shape,
                TrackColumn::Tempo,
                TrackColumn::Key,
            ];
            let column = columns.into_iter().find(|column| column.name() == value);
            state.sort_beside_set(column.expect("no such column"));
        }
    }
}

fn length_called(name: &str) -> LengthFilter {
    match name {
        "under4" => LengthFilter::Under4,
        "4to7" => LengthFilter::From4To7,
        "over7" => LengthFilter::Over7,
        _ => panic!("length is under4, 4to7 or over7"),
    }
}

/// Rest the pointer a `fraction` of the way along a graph.
fn point_along(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    graph: String,
    fraction: f32,
) -> Result<()> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let graph = window.find(SharedString::from(graph)).bounds();
        let across = (graph.size.width * fraction).min(graph.size.width - px(1.));
        let position = point(graph.left() + across, graph.center().y);
        let moved = MouseMoveEvent {
            position,
            ..Default::default()
        };
        window.dispatch_event(PlatformInput::MouseMove(moved), cx);
    })?;
    cx.run_until_parked();
    Ok(())
}

/// The first song of the set's second section, or of the set when that has none.
fn middle_song(set: &Set) -> TrackId {
    let second = set.sections().get(1);
    let song = second.and_then(|section| section.songs.first().copied());
    song.or_else(|| set.songs().next())
        .expect("no song in the set")
}

/// The first song whose tags say so.
fn song_saying(state: &LibraryState, says: impl Fn(&TrackTags) -> bool) -> TrackId {
    let mut songs = state.tracks().all().iter();
    let song = songs.find(|song| says(&song.track.tags));
    song.expect("no such song").track.id()
}

fn press(cx: &mut HeadlessAppContext, window: AnyWindowHandle, key: &str) -> Result<()> {
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.press(key, cx);
    })?;
    cx.run_until_parked();
    Ok(())
}

/// Pick up what is at `from` and hold it at `to`.
fn carry(from: Point<Pixels>, to: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let pick_up = MouseDownEvent {
        position: from,
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    };
    window.dispatch_event(PlatformInput::MouseDown(pick_up), cx);
    for position in [from + point(px(8.), px(8.)), to, to] {
        let carried = MouseMoveEvent {
            position,
            pressed_button: Some(MouseButton::Left),
            ..Default::default()
        };
        window.dispatch_event(PlatformInput::MouseMove(carried), cx);
        window.render_frame(cx);
    }
}

/// The output of a task already run to completion.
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

/// An update a quarter of the way through listening, two minutes in.
fn made_up_update() -> RunningJob {
    let started = Instant::now() - Duration::from_secs(120);
    let mut job = RunningJob::new(JobId(u64::MAX), JobKind::Update);
    job.record_at(JobUpdate::Step(UpdateStep::Listen), started);
    job.record_at(JobUpdate::Started { total_weight: 100 }, started);
    job.record_at(
        JobUpdate::Advanced {
            completed_weight: 25,
        },
        started,
    );
    job
}

/// Two files here, the encoder a third of the way, and the text half waiting;
/// or, failing, stopped at the encoder.
fn made_up_download(fails: bool) -> Vec<Event> {
    let mut events = vec![
        Event::ModelFilesMissing {
            names: vec![
                "log_mel.onnx",
                "tokenizer.json",
                "encoder.onnx",
                "text.onnx",
            ],
        },
        Event::ModelFileDownloaded {
            name: "log_mel.onnx",
        },
        Event::ModelFileDownloaded {
            name: "tokenizer.json",
        },
        Event::ModelFileProgress {
            name: "encoder.onnx",
            progress: DownloadProgress {
                received_bytes: 412_000_000,
                total_bytes: Some(1_240_000_000),
            },
        },
    ];
    if fails {
        events.push(Event::ModelDownloadFailed {
            name: "encoder.onnx",
            error: anyhow::anyhow!("Failed to download encoder.onnx: no internet connection"),
        });
    }
    events
}

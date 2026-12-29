//! The menu on a song: copy it, go to its artist or album, or add it to a tag
//! or set, or hide it. The main window draws the one menu for every list, so
//! all rows need do is ask for it.

use std::rc::Rc;

use curria::catalog::TrackId;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{
    App, Bounds, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable as _, Global,
    InteractiveElement, IntoElement, MouseButton, ParentElement as _, Pixels, Point, Render,
    Styled as _, Subscription, TestSupportExt as _, Window, anchored, canvas, deferred, div, point,
    px,
};

use crate::state::{AddChoice, AddTo, Answer, LibraryState, Narrowing};
use crate::ui::search_menu::{Choice, Choices, FindChoices, search_menu};
use crate::ui::song_clipboard;

/// Above the messages and everything else.
const LAYER: usize = 100;
const MARGIN: f32 = 8.0;

/// A row asks for its song's menu.
struct OpenSongMenu {
    song: TrackId,
    position: Point<Pixels>,
}

impl EventEmitter<OpenSongMenu> for LibraryState {}

/// Where the selected song's row is, for the keyboard to open its menu there.
#[derive(Default)]
struct SelectedRow(Option<Bounds<Pixels>>);

impl Global for SelectedRow {}

/// Open the song's menu on a right-click, leaving the selection alone.
pub fn opens_song_menu<Row: InteractiveElement>(
    row: Row,
    song: TrackId,
    state: &Entity<LibraryState>,
) -> Row {
    let state = state.clone();
    row.on_mouse_down(MouseButton::Right, move |event, window, cx| {
        window.prevent_default();
        cx.stop_propagation();
        let position = event.position;
        state.update(cx, |_, cx| cx.emit(OpenSongMenu { song, position }));
    })
}

/// Laid over a selected song's row, to know where it is.
pub fn selected_row_marker(
    song: TrackId,
    state: &Entity<LibraryState>,
) -> impl IntoElement + use<> {
    let state = state.clone();
    canvas(
        move |bounds, _, cx| {
            if state.read(cx).song_in_hand() == Some(song) {
                cx.set_global(SelectedRow(Some(bounds)));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

struct OpenMenu {
    menu: Entity<PopupMenu>,
    position: Point<Pixels>,
    keys_before: Option<FocusHandle>,
    _closing: Subscription,
}

pub struct SongMenu {
    state: Entity<LibraryState>,
    /// The main window, which takes the keys back.
    keys_go_back_to: FocusHandle,
    open: Option<OpenMenu>,
    _asked: Subscription,
}

impl SongMenu {
    pub fn new(
        state: Entity<LibraryState>,
        keys_go_back_to: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let asked = cx.subscribe_in(
            &state,
            window,
            |this, _, asked: &OpenSongMenu, window, cx| {
                this.open(asked.song, asked.position, window, cx)
            },
        );
        Self {
            state,
            keys_go_back_to,
            open: None,
            _asked: asked,
        }
    }

    /// Until it is first drawn, an open menu has the keys unseen.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Open the selected song's menu under its row, or in the middle of the
    /// window when its row is out of sight.
    pub fn open_for_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(song) = self.state.read(cx).song_in_hand() else {
            return;
        };
        let row = cx.try_global::<SelectedRow>().and_then(|row| row.0);
        let position = match row {
            Some(row) => point(row.left() + px(MARGIN), row.bottom()),
            None => window.viewport_size().center(),
        };
        self.open(song, position, window, cx);
    }

    fn open(
        &mut self,
        song: TrackId,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.state
            .update(cx, |state, _| state.ask_where_to_add(song));
        // A menu that gives way to this one had the keys itself.
        let keys_before = match self.open.take() {
            Some(open) => open.keys_before,
            None => window.focused(cx),
        };
        let menu = self.menu_of(song, window, cx);
        let closing = cx.subscribe_in(&menu, window, |this, menu, _: &DismissEvent, window, cx| {
            let holds_keys = menu.focus_handle(cx).contains_focused(window, cx);
            let keys_before = this.open.take().and_then(|open| open.keys_before);
            if holds_keys {
                let back_to = keys_before.as_ref().unwrap_or(&this.keys_go_back_to);
                back_to.focus(window, cx);
            }
            cx.notify();
        });
        menu.focus_handle(cx).focus(window, cx);
        self.open = Some(OpenMenu {
            menu,
            position,
            keys_before,
            _closing: closing,
        });
        cx.notify();
    }

    fn menu_of(&self, song: TrackId, window: &mut Window, cx: &mut App) -> Entity<PopupMenu> {
        let tags = self.side_menu(song, AddTo::PersonalTag, window, cx);
        let sounds = self.side_menu(song, AddTo::SoundTag, window, cx);
        let sets = self.side_menu(song, AddTo::Set, window, cx);
        let state = self.state.clone();
        let (artist, album) = {
            let state = state.read(cx);
            (state.artist_of(song), state.album_of(song))
        };
        let to_artist = go_to_item("Go to artist", artist, song, state.clone());
        let to_album = go_to_item("Go to album", album, song, state.clone());
        let hide_or_show = hide_or_show_item(song, state.clone(), cx);
        PopupMenu::build(window, cx, |menu, _, _| {
            menu.item(
                PopupMenuItem::new("Copy")
                    .on_click(move |_, _, cx| song_clipboard::copy(song, &state, cx)),
            )
            .separator()
            .item(to_artist)
            .item(to_album)
            .separator()
            .item(PopupMenuItem::submenu("Add personal tag", tags))
            .item(PopupMenuItem::submenu("Add sound tag", sounds))
            .item(PopupMenuItem::submenu("Add to set", sets))
            .separator()
            .item(hide_or_show)
        })
    }

    fn side_menu(
        &self,
        song: TrackId,
        to: AddTo,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<PopupMenu> {
        let find = choices_of(song, to, self.state.clone());
        search_menu(hint(to), &self.state, find, window, cx)
    }
}

impl Render for SongMenu {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let window_size = window.viewport_size();
        div().children(self.open.as_ref().map(|open| {
            let menu = anchored()
                .position(open.position)
                .snap_to_window_with_margin(px(MARGIN))
                .child(
                    div()
                        .id("song-menu")
                        .test_support()
                        .child(open.menu.clone()),
                );
            // What is behind the menu does not scroll away from under it.
            let behind = div()
                .w(window_size.width)
                .h(window_size.height)
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(menu);
            deferred(anchored().position(point(px(0.), px(0.))).child(behind)).with_priority(LAYER)
        }))
    }
}

/// Forget where the selected song was, before the rows are drawn again.
pub fn forget_selected_row(cx: &mut App) {
    cx.set_global(SelectedRow(None));
}

/// Disabled when the song does not say where that is.
fn go_to_item(
    words: &'static str,
    narrowing: Option<Narrowing>,
    song: TrackId,
    state: Entity<LibraryState>,
) -> PopupMenuItem {
    let item = PopupMenuItem::new(words);
    let Some(narrowing) = narrowing else {
        return item.disabled(true);
    };
    item.on_click(move |_, _, cx| {
        state.update(cx, |state, cx| {
            state.go_to(narrowing.clone(), song);
            cx.notify();
        })
    })
}

fn hide_or_show_item(song: TrackId, state: Entity<LibraryState>, cx: &App) -> PopupMenuItem {
    let is_hidden = state.read(cx).is_hidden(song);
    let words = if is_hidden { "Show again" } else { "Hide song" };
    PopupMenuItem::new(words).on_click(move |_, _, cx| {
        state.update(cx, |state, cx| {
            if is_hidden {
                state.show_song_again(song);
            } else {
                state.hide_song(song);
            }
            cx.notify();
        })
    })
}

fn hint(to: AddTo) -> &'static str {
    match to {
        AddTo::PersonalTag => "Find a personal tag",
        AddTo::SoundTag => "Find a sound tag",
        AddTo::Set => "Find a set",
    }
}

fn choices_of(song: TrackId, to: AddTo, state: Entity<LibraryState>) -> FindChoices {
    Rc::new(move |typed: &str, cx: &App| Choices {
        found: state
            .read(cx)
            .add_choices(song, to, typed)
            .into_iter()
            .map(|choice| choice_for(song, choice, state.clone()))
            .collect(),
        nothing: if state.read(cx).knows_where_to_add() {
            nothing_found(to, typed).into()
        } else {
            "Looking…".into()
        },
    })
}

fn choice_for(song: TrackId, choice: AddChoice, state: Entity<LibraryState>) -> Choice {
    let target = choice.target;
    Choice {
        name: choice.name.into(),
        note: choice.folders.map(Into::into),
        mark: choice.standing.map(|standing| mark(standing).into()),
        choose: Rc::new(move |_, cx| {
            state.update(cx, |state, cx| {
                state.add_song(song, target.clone());
                cx.notify();
            })
        }),
    }
}

fn mark(standing: Answer) -> &'static str {
    match standing {
        Answer::Yes => "✓",
        Answer::Partly => "Partly",
        Answer::No => "No",
    }
}

fn nothing_found(to: AddTo, typed: &str) -> &'static str {
    match (to, typed.trim().is_empty()) {
        (AddTo::PersonalTag, true) => "No personal tags yet",
        (AddTo::SoundTag, true) => "No sound tags yet",
        (AddTo::Set, true) => "No sets yet",
        (AddTo::PersonalTag, false) => "No personal tag has that name",
        (AddTo::SoundTag, false) => "No sound tag has that name",
        (AddTo::Set, false) => "No set has that name",
    }
}

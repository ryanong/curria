//! The main window's answers to the app-wide actions. A handler is listed
//! only while its action can run, so the menu bar greys out the rest.

use gpui_kit::base::input::{Copy, Paste};
use gpui_kit::component::menu::ShowContextMenu;
use gpui_kit::{
    Context, Div, InteractiveElement as _, KeyDownEvent, Window, prelude::FluentBuilder as _,
};

use super::MainWindow;
use crate::state::{AnswerKey, Area, LibraryState};
use crate::ui::shortcuts::*;
use crate::ui::song_clipboard;

impl MainWindow {
    pub(super) fn answer_actions(&self, frame: Div, cx: &mut Context<Self>) -> Div {
        // An open song menu has the keys: none act on the songs behind it.
        let menu_is_open = self.song_menu.read(cx).is_open();
        self.answer_anywhere(frame, cx)
            .when(!menu_is_open, |frame| self.answer_for_songs(frame, cx))
    }

    fn answer_for_songs(&self, frame: Div, cx: &mut Context<Self>) -> Div {
        let state = self.state.read(cx);
        let can_play = state.has_song_to_play();
        let has_song_in_hand = state.song_in_hand().is_some();
        let moving_line = state.sound_line().is_some();
        let takes_songs = state.navigation().current().song_target().is_some() && !moving_line;
        let answering = state.is_answering_suggestions();
        let in_a_list = state.navigation().current().lists_songs()
            && state.navigation().current() != &Area::NewSongs
            && !moving_line;
        frame
            .when(can_play, |frame| self.answer_playback(frame, cx))
            .when(in_a_list, |frame| self.answer_list_keys(frame, cx))
            .when(moving_line, |frame| self.answer_line_keys(frame, cx))
            .when(has_song_in_hand, |frame| {
                frame
                    .on_action(cx.listener(Self::show_song_menu))
                    .on_action(cx.listener(Self::copy_song))
            })
            .when(takes_songs, |frame| {
                frame.on_action(cx.listener(Self::paste_song))
            })
            .when(answering, |frame| {
                frame.on_key_down(cx.listener(Self::answer_suggestion))
            })
    }

    fn answer_anywhere(&self, frame: Div, cx: &mut Context<Self>) -> Div {
        frame
            .on_action(cx.listener(|_, _: &CloseWindow, window, _| window.remove_window()))
            .on_action(cx.listener(|_, _: &Minimize, window, _| window.minimize_window()))
            .on_action(cx.listener(|_, _: &ToggleFullScreen, window, _| window.toggle_fullscreen()))
            .on_action(cx.listener(|this, _: &OpenLibrary, _, cx| this.open(Area::Library, cx)))
            .on_action(cx.listener(|this, _: &OpenNewSongs, _, cx| this.open(Area::NewSongs, cx)))
            .on_action(cx.listener(|this, _: &OpenPersonalTags, _, cx| this.open(Area::Tags, cx)))
            .on_action(cx.listener(|this, _: &OpenSoundTags, _, cx| this.open(Area::Sounds, cx)))
            .on_action(cx.listener(|this, _: &OpenSources, _, cx| this.open(Area::Sources, cx)))
            .on_action(cx.listener(|this, _: &OpenSettings, _, cx| this.open(Area::Settings, cx)))
            .on_action(cx.listener(Self::find_songs))
            .on_action(cx.listener(Self::find_in_sidebar))
            .on_action(
                cx.listener(|this, _: &NewTag, _, cx| this.change(cx, LibraryState::open_new_tag)),
            )
            .on_action(
                cx.listener(|this, _: &NewSet, _, cx| this.change(cx, LibraryState::create_set)),
            )
            .on_action(cx.listener(|this, _: &UpdateLibrary, _, cx| {
                this.change(cx, LibraryState::update_library)
            }))
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.change(cx, LibraryState::cancel)))
    }

    /// The answer keys belong to a tag's Suggestions, not to the menu bar.
    /// Holding one down answers a single song.
    fn answer_suggestion(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if is_typing(window) || event.keystroke.modifiers.modified() {
            return;
        }
        let Some(key) = AnswerKey::for_key(&event.keystroke.key) else {
            return;
        };
        cx.stop_propagation();
        if !event.is_held {
            self.change(cx, |state| state.press_answer_key(key));
        }
    }

    fn show_song_menu(&mut self, _: &ShowContextMenu, window: &mut Window, cx: &mut Context<Self>) {
        self.song_menu
            .update(cx, |menu, cx| menu.open_for_selected(window, cx));
    }

    /// A text field with nothing selected in it passes Copy on.
    fn copy_song(&mut self, _: &Copy, window: &mut Window, cx: &mut Context<Self>) {
        let song = self.state.read(cx).song_in_hand();
        if let Some(song) = song.filter(|_| !is_typing(window)) {
            song_clipboard::copy(song, &self.state, cx);
        }
    }

    fn paste_song(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(song) = song_clipboard::copied(cx).filter(|_| !is_typing(window)) {
            self.change(cx, |state| state.paste_song(song));
        }
    }

    fn answer_playback(&self, frame: Div, cx: &mut Context<Self>) -> Div {
        frame
            .on_action(cx.listener(|this, _: &PlayOrPause, _, cx| {
                this.change(cx, LibraryState::play_or_pause_anything)
            }))
            .on_action(
                cx.listener(|this, _: &JumpBack, _, cx| this.change(cx, LibraryState::jump_back)),
            )
            .on_action(cx.listener(|this, _: &JumpForward, _, cx| {
                this.change(cx, LibraryState::jump_forward)
            }))
            .on_action(cx.listener(|this, _: &PreviousSong, _, cx| {
                this.change(cx, LibraryState::play_previous_song)
            }))
            .on_action(cx.listener(|this, _: &NextSong, _, cx| {
                this.change(cx, LibraryState::play_next_song)
            }))
    }

    fn answer_list_keys(&self, frame: Div, cx: &mut Context<Self>) -> Div {
        frame
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.change(cx, |state| state.select_listed_beside(false))
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.change(cx, |state| state.select_listed_beside(true))
            }))
            .on_action(cx.listener(Self::play_selected))
    }

    /// The keys that go through a list move a sound's line, a song at a time.
    fn answer_line_keys(&self, frame: Div, cx: &mut Context<Self>) -> Div {
        frame
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| {
                this.change(cx, |state| state.move_sound_line_by_one(false))
            }))
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| {
                this.change(cx, |state| state.move_sound_line_by_one(true))
            }))
    }

    fn play_selected(&mut self, _: &PlaySelected, _: &mut Window, cx: &mut Context<Self>) {
        let Some(song) = self.state.read(cx).navigation().selected() else {
            return;
        };
        let list = self.open_list.with(song, cx);
        self.change(cx, |state| state.play_selected(list));
    }

    fn open(&self, area: Area, cx: &mut Context<Self>) {
        self.change(cx, |state| state.open_area(area));
    }

    fn find_songs(&mut self, _: &FindSongs, window: &mut Window, cx: &mut Context<Self>) {
        self.change(cx, LibraryState::open_area_with_search);
        self.library
            .update(cx, |library, cx| library.focus_search(window, cx));
    }

    fn find_in_sidebar(&mut self, _: &FindInSidebar, window: &mut Window, cx: &mut Context<Self>) {
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.focus_find(window, cx));
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }
}

fn is_typing(window: &Window) -> bool {
    window.context_stack().iter().any(|on| on.contains("Input"))
}

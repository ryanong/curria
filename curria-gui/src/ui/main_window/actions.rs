//! The main window's answers to the app-wide actions. A handler is listed
//! only while its action can run, so the menu bar greys out the rest.

use gpui_kit::{
    Context, Div, InteractiveElement as _, KeyDownEvent, Window, prelude::FluentBuilder as _,
};

use super::MainWindow;
use crate::state::{AnswerKey, Area, LibraryState};
use crate::ui::shortcuts::*;

impl MainWindow {
    pub(super) fn answer_actions(&self, frame: Div, cx: &mut Context<Self>) -> Div {
        let state = self.state.read(cx);
        let can_play = state.has_song_to_play();
        let answering = state.is_answering_suggestions();
        let in_a_list = state.navigation().current().lists_songs()
            && state.navigation().current() != &Area::NewSongs;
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
            .on_action(cx.listener(Self::new_tag))
            .on_action(
                cx.listener(|this, _: &NewSet, _, cx| this.change(cx, LibraryState::create_set)),
            )
            .on_action(cx.listener(|this, _: &UpdateLibrary, _, cx| {
                this.change(cx, LibraryState::update_library)
            }))
            .on_action(cx.listener(|this, _: &Cancel, _, cx| this.change(cx, LibraryState::cancel)))
            .when(can_play, |frame| self.answer_playback(frame, cx))
            .when(in_a_list, |frame| self.answer_list_keys(frame, cx))
            .when(answering, |frame| {
                frame.on_key_down(cx.listener(Self::answer_suggestion))
            })
    }

    /// The answer keys belong to a tag's Suggestions, not to the menu bar.
    /// Holding one down answers a single song.
    fn answer_suggestion(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let typing = window.context_stack().iter().any(|on| on.contains("Input"));
        if typing || event.keystroke.modifiers.modified() {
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

    fn find_in_sidebar(
        &mut self,
        _: &FindInSidebar,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.focus_find(window, cx));
    }

    fn new_tag(&mut self, _: &NewTag, window: &mut Window, cx: &mut Context<Self>) {
        self.tags
            .update(cx, |tags, cx| tags.start_new_tag(window, cx));
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }
}

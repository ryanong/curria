//! Setting the tempo of the song in the details panel, by typing or tapping.

use std::time::Instant;

use curria::ListedTrack;
use curria::catalog::TrackId;
use gpui_kit::base::input::Escape;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Role, StatefulInteractiveElement as _,
    Styled as _, Subscription, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
    rgb,
};

use crate::look::{self, ACCENT, TEXT_MUTED};
use crate::state::{LibraryState, TapTempo, TrackRow};
use crate::ui::controls::outlined_button;

const PROBLEM: look::Rgb = 0xffb59c;
const TAP_KEY: &str = "t";

pub struct TempoEditor {
    state: Entity<LibraryState>,
    input: Entity<InputState>,
    editing: Option<Editing>,
    _subscriptions: Vec<Subscription>,
}

struct Editing {
    song: TrackId,
    taps: TapTempo,
    refusal: Option<String>,
}

impl TempoEditor {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .validate(|typed, _| typed.chars().all(|typed| typed.is_ascii_digit()))
        });
        let subscriptions = vec![
            cx.observe_in(&state, window, Self::on_state_change),
            cx.subscribe_in(&input, window, Self::on_input),
        ];
        Self {
            state,
            input,
            editing: None,
            _subscriptions: subscriptions,
        }
    }

    /// Whether the keys pressed belong to the tempo being set.
    pub fn has_keys(&self, window: &Window, cx: &App) -> bool {
        self.editing.is_some() && self.input.focus_handle(cx).is_focused(window)
    }

    /// Start from the number shown, if any, selected so that typing replaces it.
    pub fn start(&mut self, song: &TrackRow, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = Some(Editing {
            song: song.id,
            taps: TapTempo::default(),
            refusal: None,
        });
        self.input.update(cx, |input, cx| {
            input.set_value(shown_number(song), window, cx);
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        cx.notify();
    }

    /// Another song in the panel ends the editing without saving.
    fn on_state_change(
        &mut self,
        state: Entity<LibraryState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = state.read(cx).selected_id();
        if self
            .editing
            .as_ref()
            .is_some_and(|editing| Some(editing.song) != shown)
        {
            self.stop(window, cx);
        }
        cx.notify();
    }

    fn on_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::PressEnter { .. } => self.save(window, cx),
            InputEvent::Change => self.refuse(None, cx),
            _ => {}
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(song) = self.editing.as_ref().map(|editing| editing.song) else {
            return;
        };
        let typed = self.input.read(cx).value().to_string();
        let saved = self
            .state
            .update(cx, |state, _| state.set_tempo(song, &typed));
        match saved {
            Ok(()) => self.stop(window, cx),
            Err(reason) => self.refuse(Some(reason), cx),
        }
    }

    fn refuse(&mut self, reason: Option<String>, cx: &mut Context<Self>) {
        if let Some(editing) = &mut self.editing {
            editing.refusal = reason;
        }
        cx.notify();
    }

    fn cancel(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(window, cx);
    }

    /// The main window takes the keys back when it hears of a change.
    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let had_keys = self.has_keys(window, cx);
        self.editing = None;
        if had_keys {
            window.blur(cx);
            self.state.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }

    fn use_original(&mut self, song: TrackId, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(window, cx);
        self.state
            .update(cx, |state, _| state.use_original_tempo(song));
    }

    // ── Tapping ─────────────────────────────────────────────────────────

    /// The field takes digits only, so T is free. It comes before the field.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = event.keystroke.modifiers;
        if event.keystroke.key != TAP_KEY || held.platform || held.control || held.alt {
            return;
        }
        cx.stop_propagation();
        if !event.is_held {
            self.tap(window, cx);
        }
    }

    fn tap(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &mut self.editing else {
            return;
        };
        let tapped = editing.taps.tap(Instant::now());
        self.input.update(cx, |input, cx| {
            if let Some(bpm) = tapped {
                input.set_value(bpm.to_string(), window, cx);
            }
            // A click on Tap took the keys, and Return is to save.
            input.focus(window, cx);
        });
        if tapped.is_some() {
            self.refuse(None, cx);
        }
    }

    // ── Showing ─────────────────────────────────────────────────────────

    fn render_field(&self, editing: &Editing, cx: &mut Context<Self>) -> AnyElement {
        let note = match &editing.refusal {
            Some(reason) => div().text_color(rgb(PROBLEM)).child(reason.clone()),
            None => div()
                .text_color(rgb(TEXT_MUTED))
                .child("Type it, or tap along with T. Return saves."),
        };
        v_flex()
            .gap(px(6.))
            .capture_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(Self::cancel))
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .w(px(88.))
                            .child(Input::new(&self.input).aria_label("Tempo in BPM")),
                    )
                    .child(div().text_color(rgb(TEXT_MUTED)).child("BPM"))
                    .child(
                        outlined_button("tap-tempo", "Tap", cx)
                            .on_click(cx.listener(|this, _, window, cx| this.tap(window, cx))),
                    ),
            )
            .child(note.text_size(px(look::size::SMALL)))
            .into_any_element()
    }

    fn render_use_original(&self, song: TrackId, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .gap(px(8.))
            .text_size(px(look::size::SMALL))
            .child(div().text_color(rgb(TEXT_MUTED)).child("You set the tempo"))
            .child(
                div()
                    .id("use-original-tempo")
                    .role(Role::Button)
                    .cursor_pointer()
                    .text_color(rgb(ACCENT))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.use_original(song, window, cx)),
                    )
                    .child("Use original")
                    .test_support(),
            )
            .into_any_element()
    }
}

impl Render for TempoEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = self
            .state
            .read(cx)
            .selected_song()
            .filter(|song| is_chosen(song))
            .map(|song| song.track.id());
        let field = self
            .editing
            .as_ref()
            .map(|editing| self.render_field(editing, cx));
        let use_original = chosen.map(|song| self.render_use_original(song, cx));
        v_flex()
            .flex_none()
            .when(field.is_some() || use_original.is_some(), |tempo| {
                tempo.pt(px(8.))
            })
            .gap(px(6.))
            .children(field)
            .children(use_original)
    }
}

fn is_chosen(song: &ListedTrack) -> bool {
    song.tempo.is_chosen()
}

/// Without the mark of an estimate, which cannot be typed.
fn shown_number(song: &TrackRow) -> String {
    let bpm = song.tempo.bpm();
    bpm.map(|bpm| bpm.round().to_string()).unwrap_or_default()
}

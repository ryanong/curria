use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::keyboard::{KEYED_TAGS, TagKeys};
use crate::look::{
    self, ACCENT, BACKGROUND, BORDER, ON_ACCENT, OUTLINE, RAISED, SELECTED, TEXT, TEXT_MUTED,
    TEXT_SOFT,
};
use crate::state::SoundSwitch;
use crate::state::{Answer, KeyPress, LibraryState, ReviewAction, ReviewedSong, Standing};
use crate::ui::controls::{filled_button, plain_button, variant};
use crate::ui::words::headline;

const CONFIRM_HEIGHT: f32 = 48.0;
const TAG_ROW_HEIGHT: f32 = 44.0;
/// Two rows side by side when each gets this much room, else one.
const TAG_ROW_MIN: f32 = 170.0;

/// Plays one unrated song at a time, with curria's suggested tags filled in
/// for the user to change and confirm.
pub struct NewSongsScreen {
    state: Entity<LibraryState>,
    focus: FocusHandle,
    sound_keys: TagKeys,
    new_tag: Entity<InputState>,
    adding_tag: bool,
    _subscriptions: Vec<Subscription>,
}

impl NewSongsScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_tag = cx.new(|cx| InputState::new(window, cx).placeholder("Tag name"));
        let screen = cx.weak_entity();
        let layout_changes = cx.on_keyboard_layout_change(move |cx| {
            screen
                .update(cx, |screen, cx| {
                    screen.sound_keys = TagKeys::right_hand_of_current_layout();
                    cx.notify();
                })
                .ok();
        });
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&new_tag, window, Self::on_tag_input),
            layout_changes,
        ];
        Self {
            state,
            focus: cx.focus_handle(),
            sound_keys: TagKeys::right_hand_of_current_layout(),
            new_tag,
            adding_tag: false,
            _subscriptions: subscriptions,
        }
    }

    // ── Keys ────────────────────────────────────────────────────────────

    /// Hear the keyboard, unless something on the screen already does.
    pub fn take_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
    }

    /// Runs before a focused button sees the key, so Enter confirms the song
    /// rather than pressing whichever button was clicked last.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let held = event.keystroke.modifiers;
        if held.platform || held.control || held.alt {
            return;
        }
        let press = KeyPress {
            name: &event.keystroke.key,
            types: event.keystroke.key_char.as_deref(),
        };
        let typing_name = self.new_tag.focus_handle(cx).is_focused(window);
        let Some(action) = ReviewAction::for_key(press, &self.sound_keys, typing_name) else {
            return;
        };
        cx.stop_propagation();
        if !event.is_held {
            self.act(action, cx);
        }
    }

    fn act(&self, action: ReviewAction, cx: &mut Context<Self>) {
        self.change(cx, |state| state.do_while_reviewing(action));
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    // ── Creating a tag ──────────────────────────────────────────────────

    fn on_tag_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::PressEnter { .. } = event {
            self.create_typed_tag(window, cx);
        }
    }

    fn start_adding_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding_tag = true;
        self.new_tag.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn create_typed_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.new_tag.read(cx).value().to_string();
        self.adding_tag = false;
        self.new_tag
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.focus.focus(window, cx);
        self.change(cx, |state| state.create_tag_while_reviewing(&typed));
    }

    fn render_create_tag(&self, height: f32, cx: &mut Context<Self>) -> AnyElement {
        if !self.adding_tag {
            return plain_button("open-create-tag", "Create a tag", TEXT_SOFT, cx)
                .w_full()
                .h(px(height))
                .px(px(4.))
                .rounded(px(10.))
                .border_1()
                .border_dashed()
                .border_color(rgb(OUTLINE))
                .font_weight(FontWeight::MEDIUM)
                .on_click(cx.listener(|this, _, window, cx| this.start_adding_tag(window, cx)))
                .into_any_element();
        }
        v_flex()
            .min_w_0()
            .gap(px(6.))
            .child(
                Input::new(&self.new_tag)
                    .aria_label("New tag name")
                    .h(px(48.)),
            )
            .child(
                filled_button("create-tag", "Create tag", TEXT, BACKGROUND, cx)
                    .w_full()
                    .on_click(cx.listener(|this, _, window, cx| this.create_typed_tag(window, cx))),
            )
            .into_any_element()
    }

    // ── The open song ───────────────────────────────────────────────────

    fn render_tags(
        &self,
        song: &ReviewedSong,
        tags: &[String],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let numbers = TagKeys::numbers();
        let colours: Vec<_> = {
            let palette = self.state.read(cx).tag_colours();
            tags.iter().map(|tag| palette.of(tag)).collect()
        };
        let rows: Vec<_> = tags
            .iter()
            .enumerate()
            .map(|(nth, tag)| {
                tag_row(
                    nth,
                    tag,
                    numbers.letter(nth),
                    colours[nth],
                    song.answer_for(tag),
                )
                .on_click(
                    cx.listener(move |this, _, _, cx| this.act(ReviewAction::StepTag(nth), cx)),
                )
                .into_any_element()
            })
            .collect();
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap(px(6.))
            .children(
                rows.into_iter()
                    .map(|row| div().flex_1().min_w(px(TAG_ROW_MIN)).child(row)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w(px(TAG_ROW_MIN))
                    .child(self.render_create_tag(TAG_ROW_HEIGHT, cx)),
            )
    }

    fn render_confirm_bar(
        &self,
        song: &ReviewedSong,
        tags: &[String],
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let instead = match song.standing() {
            Standing::Waiting | Standing::Skipped => Some(("Later", ReviewAction::Skip)),
            Standing::Confirmed => Some(("Clear answer", ReviewAction::ClearAnswer)),
            Standing::RatedElsewhere => None,
        };
        let instead = instead.map(|(word, action)| {
            plain_button("instead-of-confirming", word, TEXT, cx)
                .flex_none()
                .px(px(18.))
                .h(px(CONFIRM_HEIGHT))
                .rounded(px(CONFIRM_HEIGHT / 2.))
                .border_1()
                .border_color(rgb(BORDER))
                .on_click(cx.listener(move |this, _, _, cx| this.act(action, cx)))
        });
        h_flex()
            .flex_none()
            .gap(px(8.))
            .pt(px(4.))
            .child(
                confirm_button(confirm_words(song), song.summary(tags), cx)
                    .on_click(cx.listener(|this, _, _, cx| this.act(ReviewAction::Confirm, cx))),
            )
            .children(instead)
    }

    /// Below the song's facts: its tags as tiles, its sound tags as pills,
    /// and Confirm.
    fn render_song(&self, song: &ReviewedSong, cx: &mut Context<Self>) -> AnyElement {
        let tags = self.state.read(cx).review_tags();
        let keys = format!("· press 1–{} to cycle", tags.len().min(KEYED_TAGS));
        v_flex()
            .flex_none()
            .gap(px(20.))
            .child(
                v_flex()
                    .pt(px(18.))
                    .border_t_1()
                    .border_color(rgb(SELECTED))
                    .child(heading("Personal tags", keys))
                    .child(self.render_tags(song, &tags, cx))
                    .child(
                        div()
                            .mt(px(8.))
                            .text_size(px(look::size::CAPTION))
                            .text_color(rgb(TEXT_MUTED))
                            .child(hint(song)),
                    ),
            )
            .child(self.render_sounds(cx))
            .child(self.render_confirm_bar(song, &tags, cx))
            .into_any_element()
    }

    fn render_sounds(&self, cx: &mut Context<Self>) -> AnyElement {
        let switches = self.state.read(cx).sound_switches();
        let pills: Vec<_> = switches
            .into_iter()
            .enumerate()
            .map(|(nth, switch)| self.render_sound(nth, switch, cx))
            .collect();
        v_flex()
            .flex_none()
            .child(heading("Sound tags", "· added on their own".into()))
            .child(h_flex().flex_wrap().gap(px(6.)).children(pills))
            .into_any_element()
    }

    fn render_sound(&self, nth: usize, switch: SoundSwitch, cx: &mut Context<Self>) -> AnyElement {
        let key = self
            .sound_keys
            .letter(nth)
            .map(|key| key_mark(key.to_string()));
        let sign = if switch.is_on { "×" } else { "+" };
        h_flex()
            .id(("sound-pill", nth))
            .flex_none()
            .gap(px(6.))
            .min_h(px(30.))
            .px(px(10.))
            .rounded(px(15.))
            .border_1()
            .map(|pill| {
                if switch.is_on {
                    pill.border_color(rgb(RAISED)).bg(rgb(RAISED))
                } else {
                    pill.border_dashed().border_color(rgb(BORDER))
                }
            })
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, _, _, cx| this.act(ReviewAction::ToggleSound(nth), cx)),
            )
            .children(key)
            .child(switch.term)
            .child(
                div()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(rgb(TEXT_MUTED))
                    .child(switch.likeness),
            )
            .child(sign)
            .into_any_element()
    }

    fn render_end(&self, cx: &mut Context<Self>) -> AnyElement {
        let skipped = self.state.read(cx).new_songs().waiting();
        let title = if skipped == 0 {
            "All checked"
        } else {
            "That's all of them"
        };
        let note = (skipped > 0).then_some("The ones you skipped are still in the list.");
        v_flex()
            .flex_none()
            .child(
                v_flex()
                    .gap(px(12.))
                    .child(headline(title.into(), 40.0))
                    .children(note),
            )
            .into_any_element()
    }

    fn render_main(&self, cx: &mut Context<Self>) -> AnyElement {
        let queue = self.state.read(cx).new_songs();
        if queue.is_loading() {
            return div()
                .text_color(rgb(TEXT_MUTED))
                .child("Looking for new songs…")
                .into_any_element();
        }
        match queue.open().cloned() {
            Some(song) => self.render_song(&song, cx),
            None => self.render_end(cx),
        }
    }
}

/// `Personal tags · press 1–4 to cycle`.
fn heading(name: &'static str, note: String) -> impl IntoElement {
    h_flex()
        .flex_none()
        .flex_wrap()
        .items_baseline()
        .gap(px(6.))
        .mb(px(8.))
        .child(div().font_weight(FontWeight::BOLD).child(name))
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(TEXT_MUTED))
                .child(note),
        )
}

/// A personal tag as a row: its key, colour, name and the answer.
fn tag_row(
    nth: usize,
    tag: &str,
    key: Option<char>,
    colour: look::Rgb,
    answer: Answer,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (word, ink) = match answer {
        Answer::Yes => ("Yes", ACCENT),
        Answer::Partly => ("Partly", TEXT_MUTED),
        Answer::No => ("No", TEXT_MUTED),
    };
    h_flex()
        .id(("tag-row", nth))
        .min_w_0()
        .gap(px(8.))
        .min_h(px(TAG_ROW_HEIGHT))
        .px(px(12.))
        .rounded(px(10.))
        .bg(rgb(if answer == Answer::Yes {
            SELECTED
        } else {
            RAISED
        }))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .children(key.map(|key| key_mark(key.to_string())))
        .child(
            div()
                .size(px(8.))
                .flex_none()
                .rounded_full()
                .bg(rgb(colour)),
        )
        .child(div().min_w_0().truncate().child(tag.to_string()))
        .child(
            div()
                .ml_auto()
                .flex_none()
                .text_size(px(look::size::CAPTION))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgb(ink))
                .child(word),
        )
}

fn key_mark(key: String) -> impl IntoElement {
    div()
        .flex_none()
        .text_size(px(11.))
        .font_weight(FontWeight::NORMAL)
        .text_color(rgb(OUTLINE))
        .child(key)
}

fn confirm_words(song: &ReviewedSong) -> &'static str {
    if song.is_settled() {
        "Next song"
    } else {
        "Confirm"
    }
}

fn hint(song: &ReviewedSong) -> &'static str {
    match song.standing() {
        Standing::Confirmed => "You confirmed this one. Change a tag to confirm it again.",
        Standing::RatedElsewhere => "You rated this one in another part of curria.",
        Standing::Skipped => "You skipped this one. You can still confirm it.",
        Standing::Waiting if song.has_suggestions() => {
            "Curria's suggestions are filled in. Press a tag or its key to change it."
        }
        Standing::Waiting => "Curria has no suggestion for this one.",
    }
}

/// `Confirm ↵`; the label says what gets saved.
fn confirm_button(words: &'static str, summary: String, cx: &App) -> Button {
    Button::new("confirm-open")
        .custom(variant(rgb(ACCENT).into(), ON_ACCENT, cx))
        .accessibility_label(format!("{words} {summary}"))
        .bg(rgb(ACCENT))
        .flex_1()
        .min_w_0()
        .h(px(CONFIRM_HEIGHT))
        .rounded(px(CONFIRM_HEIGHT / 2.))
        .child(
            h_flex()
                .gap(px(8.))
                .text_size(px(15.))
                .font_weight(FontWeight::BOLD)
                .text_color(rgb(ON_ACCENT))
                .child(words)
                .child(div().font_weight(FontWeight::NORMAL).child("↵")),
        )
}

impl Render for NewSongsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .flex_none()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .child(self.render_main(cx))
    }
}

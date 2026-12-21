use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable as _, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::keyboard::{KEYED_TAGS, TagKeys};
use crate::look::{
    self, ACCENT, BACKGROUND, BORDER, KEY_ON_ACCENT, ON_ACCENT, OUTLINE, TEXT, TEXT_MUTED,
    TEXT_SOFT,
};
use crate::state::SoundSwitch;
use crate::state::{KeyPress, LibraryState, ReviewAction, ReviewedSong, Standing};
use crate::ui::controls::{filled_button, plain_button, variant};
use crate::ui::tag_tile::TagTile;
use crate::ui::words::headline;

const CONFIRM_HEIGHT: f32 = 76.0;
const TAGS_PER_ROW: u16 = 2;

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
                .rounded(px(14.))
                .border_2()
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
        let height = if tags.len() < KEYED_TAGS { 64.0 } else { 52.0 };
        let name_size = look::size::TITLE;
        let numbers = TagKeys::numbers();
        let tiles: Vec<_> = tags
            .iter()
            .enumerate()
            .map(|(nth, tag)| {
                TagTile {
                    tag: tag.clone(),
                    key: numbers.letter(nth),
                    answer: song.answer_for(tag),
                    height,
                    name_size,
                }
                .render(cx)
                .on_click(
                    cx.listener(move |this, _, _, cx| this.act(ReviewAction::StepTag(nth), cx)),
                )
            })
            .collect();
        div()
            .flex_none()
            .grid()
            .grid_cols(TAGS_PER_ROW)
            .gap(px(10.))
            .children(tiles)
            .child(self.render_create_tag(height, cx))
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
                .w(px(110.))
                .h(px(CONFIRM_HEIGHT))
                .rounded(px(16.))
                .border_2()
                .border_color(rgb(BORDER))
                .on_click(cx.listener(move |this, _, _, cx| this.act(action, cx)))
        });
        h_flex()
            .flex_none()
            .gap(px(12.))
            .pt(px(28.))
            .child(
                confirm_button(confirm_words(song, tags), cx)
                    .on_click(cx.listener(|this, _, _, cx| this.act(ReviewAction::Confirm, cx))),
            )
            .children(instead)
    }

    /// Below the song's facts: its tags as tiles, its sound tags as pills,
    /// and Confirm.
    fn render_song(&self, song: &ReviewedSong, cx: &mut Context<Self>) -> AnyElement {
        let tags = self.state.read(cx).review_tags();
        let count = self.render_count(cx);
        v_flex()
            .flex_none()
            .child(count)
            .child(player_keys())
            .child(tags_heading(hint(song)))
            .child(self.render_tags(song, &tags, cx))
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
            .gap(px(8.))
            .pt(px(20.))
            .child(
                div()
                    .text_size(px(look::size::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Sound tags"),
            )
            .child(h_flex().flex_wrap().gap(px(8.)).children(pills))
            .into_any_element()
    }

    fn render_sound(&self, nth: usize, switch: SoundSwitch, cx: &mut Context<Self>) -> AnyElement {
        let (fill, ink) = if switch.is_on {
            (ACCENT, ON_ACCENT)
        } else {
            (BACKGROUND, TEXT_SOFT)
        };
        let key = self.sound_keys.letter(nth).map(|key| {
            div()
                .text_size(px(look::size::CAPTION))
                .text_color(rgb(if switch.is_on {
                    KEY_ON_ACCENT
                } else {
                    TEXT_MUTED
                }))
                .child(key.to_string())
        });
        h_flex()
            .id(("sound-pill", nth))
            .flex_none()
            .gap(px(8.))
            .px(px(12.))
            .py(px(6.))
            .rounded_full()
            .border_1()
            .border_color(rgb(BORDER))
            .bg(rgb(fill))
            .text_color(rgb(ink))
            .cursor_pointer()
            .on_click(
                cx.listener(move |this, _, _, cx| this.act(ReviewAction::ToggleSound(nth), cx)),
            )
            .child(format!("{} · {}", switch.term, switch.likeness))
            .children(key)
            .into_any_element()
    }

    /// `9 to confirm`, how far along, where they came from, and Confirm all.
    fn render_count(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let state = self.state.read(cx);
        let queue = state.new_songs();
        let waiting = queue.waiting();
        let title = match waiting {
            0 => "No new songs left".to_string(),
            count => format!("{count} to confirm"),
        };
        let from = state
            .sources()
            .home_name()
            .map(|home| format!(" · added from {home}"))
            .unwrap_or_default();
        let read = state
            .sources()
            .standing()
            .and_then(|standing| standing.home_read_on.clone())
            .map(|day| format!(", read {day}"))
            .unwrap_or_default();
        let detail = format!(
            "{}{from}{read}. Nothing counts until you confirm it.",
            queue.progress()
        );
        let confirm_all = (waiting > 0).then(|| {
            plain_button("confirm-all-guesses", "Confirm all guesses", TEXT, cx).on_click(
                cx.listener(|this, _, _, cx| {
                    this.state.update(cx, |state, cx| {
                        state.confirm_all_guesses();
                        cx.notify();
                    })
                }),
            )
        });
        h_flex()
            .flex_none()
            .flex_wrap()
            .items_start()
            .gap(px(16.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(px(200.))
                    .child(
                        div()
                            .text_size(px(look::size::SECTION))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(div().text_color(rgb(TEXT_MUTED)).child(detail)),
            )
            .children(confirm_all)
    }

    fn render_end(&self, cx: &mut Context<Self>) -> AnyElement {
        let skipped = self.state.read(cx).new_songs().waiting();
        let count = self.render_count(cx);
        let title = if skipped == 0 {
            "All checked"
        } else {
            "That's all of them"
        };
        let note = (skipped > 0).then_some("The ones you skipped are still in the list.");
        v_flex()
            .flex_none()
            .child(count)
            .child(
                v_flex()
                    .pt(px(24.))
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

fn player_keys() -> impl IntoElement {
    div()
        .flex_none()
        .mt(px(4.))
        .mb(px(16.))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child("Space plays. ← → jump 10 seconds. ↑ ↓ change song. Numbers answer tags.")
}

fn tags_heading(hint: &'static str) -> impl IntoElement {
    h_flex()
        .flex_none()
        .flex_wrap()
        .justify_between()
        .gap_x(px(20.))
        .mb(px(10.))
        .child(
            div()
                .text_size(px(look::size::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Tags"),
        )
        .child(
            div()
                .min_w_0()
                .whitespace_normal()
                .text_color(rgb(TEXT_MUTED))
                .child(hint),
        )
}

fn confirm_words(song: &ReviewedSong, tags: &[String]) -> String {
    if song.is_settled() {
        "Next song".into()
    } else {
        format!("Confirm {}", song.summary(tags))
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

/// The whole summary shows, over several lines if need be: it is what gets saved.
fn confirm_button(words: String, cx: &App) -> Button {
    Button::new("confirm-open")
        .custom(variant(rgb(ACCENT).into(), ON_ACCENT, cx))
        .accessibility_label(words.clone())
        .bg(rgb(ACCENT))
        .flex_1()
        .min_w_0()
        .h_auto()
        .min_h(px(CONFIRM_HEIGHT))
        .py(px(10.))
        .rounded(px(16.))
        .child(
            h_flex()
                .w_full()
                .justify_center()
                .gap(px(10.))
                .text_color(rgb(ON_ACCENT))
                .child(
                    div()
                        .min_w_0()
                        .whitespace_normal()
                        .text_size(px(20.))
                        .line_height(px(26.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(words),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(look::size::SMALL))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgb(KEY_ON_ACCENT))
                        .child("Enter"),
                ),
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

//! The top of the journey panel: its name, which the user types over, its
//! length, Undo, and the Journeys menu for switching, starting and deleting.

use curria::journeys::JourneyId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{self, ACCENT, BORDER, OUTLINE, RAISED, TEXT, TEXT_MUTED};
use crate::state::LibraryState;
use crate::ui::journey_size::Measures;

pub struct JourneyHeader {
    state: Entity<LibraryState>,
    name: Entity<InputState>,
    /// The journey whose name the input holds, so another's replaces it.
    named: Option<JourneyId>,
    _subscriptions: Vec<Subscription>,
}

impl JourneyHeader {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&name, window, Self::on_name_input),
        ];
        Self {
            state,
            name,
            named: None,
            _subscriptions: subscriptions,
        }
    }

    fn on_name_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
            let typed = self.name.read(cx).value().to_string();
            self.change(cx, |state| state.rename_journey(&typed));
        }
    }

    /// Show the open journey's name when another journey opens.
    fn keep_name_in_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .state
            .read(cx)
            .journey_panel()
            .journey()
            .map(|journey| (journey.id, journey.name.clone()));
        let Some((id, name)) = open else { return };
        if self.named == Some(id) {
            return;
        }
        self.named = Some(id);
        self.name
            .update(cx, |input, cx| input.set_value(name, window, cx));
    }

    fn render_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let panel = self.state.read(cx).journey_panel();
        let open = panel.journey().map(|journey| journey.id);
        let entries: Vec<_> = panel
            .entries()
            .iter()
            .map(|entry| {
                let id = entry.id;
                menu_item(
                    SharedString::from(format!("journey-entry-{}", id.0)),
                    entry.name.clone(),
                    TEXT,
                )
                .when(open == Some(id), |item| item.bg(rgb(BORDER)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.change(cx, |state| state.open_journey(id))
                }))
                .into_any_element()
            })
            .collect();
        v_flex()
            .mt(px(4.))
            .mb(px(10.))
            .p(px(6.))
            .rounded(px(10.))
            .bg(rgb(RAISED))
            .children(entries)
            .child(
                menu_item("new-journey".into(), "New journey".into(), ACCENT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(
                        cx.listener(|this, _, _, cx| this.change(cx, LibraryState::create_journey)),
                    ),
            )
            .child(
                menu_item(
                    "delete-journey".into(),
                    "Delete this journey".into(),
                    TEXT_MUTED,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::delete_journey)),
                ),
            )
            .into_any_element()
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }
}

impl Render for JourneyHeader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.keep_name_in_step(window, cx);
        let panel = self.state.read(cx).journey_panel();
        let m = Measures::of(panel.is_expanded());
        let (can_undo, menu_open) = (panel.can_undo(), panel.is_menu_open());
        let totals = self
            .state
            .read(cx)
            .journey_view()
            .map(|view| view.totals())
            .unwrap_or_default();
        let send_words = self.state.read(cx).send_words();
        let size_word = if m.expanded { "Shrink" } else { "Expand" };
        v_flex()
            .child(
                h_flex()
                    .gap(px(4.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(look::font::DISPLAY)
                            .text_size(px(m.name))
                            .font_weight(FontWeight::BOLD)
                            .child(
                                Input::new(&self.name)
                                    .appearance(false)
                                    .aria_label("Journey name"),
                            ),
                    )
                    .child(
                        text_button("journey-size", size_word, true).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.change(cx, LibraryState::expand_or_shrink_journey)
                            },
                        )),
                    )
                    .when(!m.expanded, |row| {
                        row.child(
                            text_button("journey-hide", "Hide", true).on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.change(cx, LibraryState::show_or_hide_journey)
                                },
                            )),
                        )
                    }),
            )
            .child(
                h_flex()
                    .text_color(rgb(TEXT_MUTED))
                    .child(div().flex_1().child(totals))
                    .child(
                        text_button("journey-undo", "Undo", can_undo).on_click(cx.listener(
                            |this, _, _, cx| this.change(cx, LibraryState::undo_journey_edit),
                        )),
                    )
                    .child(send_button(send_words).on_click(
                        cx.listener(|this, _, _, cx| this.change(cx, LibraryState::send_journey)),
                    ))
                    .child(
                        text_button("journey-menu", "Journeys", true).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.change(cx, LibraryState::open_or_close_journey_menu)
                            },
                        )),
                    ),
            )
            .when(menu_open, |header| header.child(self.render_menu(cx)))
    }
}

fn menu_item(id: SharedString, words: String, ink: look::Rgb) -> Stateful<Div> {
    div()
        .id(id)
        .min_h(px(40.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(ink))
        .cursor_pointer()
        .hover(|item| item.bg(rgb(BORDER)))
        .child(words)
}

fn send_button(words: String) -> Stateful<Div> {
    div()
        .id("journey-send")
        .min_h(px(36.))
        .px(px(8.))
        .flex()
        .items_center()
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(ACCENT))
        .cursor_pointer()
        .child(words)
}

pub fn text_button(id: &'static str, words: &'static str, enabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .min_h(px(36.))
        .px(px(8.))
        .flex()
        .items_center()
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if enabled { TEXT } else { OUTLINE }))
        .when(enabled, |button| button.cursor_pointer())
        .child(words)
}

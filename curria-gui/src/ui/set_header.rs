//! The top of the set panel: its name, which the user types over, its
//! length, Undo, and the Sets menu for switching, starting and deleting.

use curria::sets::SetId;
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
use crate::ui::set_size::Measures;

pub struct SetHeader {
    state: Entity<LibraryState>,
    name: Entity<InputState>,
    /// The set whose name the input holds, so another's replaces it.
    named: Option<SetId>,
    _subscriptions: Vec<Subscription>,
}

impl SetHeader {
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
            self.change(cx, |state| state.rename_set(&typed));
        }
    }

    /// Show the open set's name when another set opens.
    fn keep_name_in_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self
            .state
            .read(cx)
            .set_panel()
            .set()
            .map(|set| (set.id, set.name.clone()));
        let Some((id, name)) = open else { return };
        if self.named == Some(id) {
            return;
        }
        self.named = Some(id);
        self.name
            .update(cx, |input, cx| input.set_value(name, window, cx));
    }

    fn render_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let panel = self.state.read(cx).set_panel();
        let open = panel.set().map(|set| set.id);
        let entries: Vec<_> = panel
            .entries()
            .iter()
            .map(|entry| {
                let id = entry.id;
                menu_item(
                    SharedString::from(format!("set-entry-{}", id.0)),
                    entry.name.clone(),
                    TEXT,
                )
                .when(open == Some(id), |item| item.bg(rgb(BORDER)))
                .on_click(
                    cx.listener(move |this, _, _, cx| this.change(cx, |state| state.open_set(id))),
                )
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
                menu_item("new-set".into(), "New set".into(), ACCENT)
                    .font_weight(FontWeight::SEMIBOLD)
                    .on_click(
                        cx.listener(|this, _, _, cx| this.change(cx, LibraryState::create_set)),
                    ),
            )
            .child(
                menu_item("rename-set".into(), "Rename".into(), TEXT).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.name.update(cx, |input, cx| input.focus(window, cx));
                    },
                )),
            )
            .child(
                menu_item("duplicate-set".into(), "Duplicate".into(), TEXT).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::duplicate_set)),
                ),
            )
            .child(
                menu_item("delete-set".into(), "Delete set".into(), TEXT_MUTED).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::delete_set)),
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

impl Render for SetHeader {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.keep_name_in_step(window, cx);
        let panel = self.state.read(cx).set_panel();
        let m = Measures::of(panel.is_expanded());
        let (can_undo, menu_open) = (panel.can_undo(), panel.is_menu_open());
        let totals = self
            .state
            .read(cx)
            .set_view()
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
                                    .aria_label("Set name"),
                            ),
                    )
                    .child(
                        text_button("set-size", size_word, true).on_click(cx.listener(
                            |this, _, _, cx| this.change(cx, LibraryState::expand_or_shrink_set),
                        )),
                    )
                    .when(!m.expanded, |row| {
                        row.child(text_button("set-hide", "Hide", true).on_click(cx.listener(
                            |this, _, _, cx| this.change(cx, LibraryState::show_or_hide_set),
                        )))
                    }),
            )
            .child(
                h_flex()
                    .text_color(rgb(TEXT_MUTED))
                    .child(div().flex_1().child(totals))
                    .child(text_button("set-undo", "Undo", can_undo).on_click(
                        cx.listener(|this, _, _, cx| this.change(cx, LibraryState::undo_set_edit)),
                    ))
                    .child(send_button(send_words).on_click(
                        cx.listener(|this, _, _, cx| this.change(cx, LibraryState::send_set)),
                    ))
                    .child(text_button("set-menu", "Sets", true).on_click(cx.listener(
                        |this, _, _, cx| this.change(cx, LibraryState::open_or_close_set_menu),
                    ))),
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
        .id("set-send")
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

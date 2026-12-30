//! The top of the set panel: its name, which the user types over, its
//! length, Undo, and the Sets menu for switching, starting and deleting.

use curria::sets::SetId;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, deferred, div,
    prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{self, ACCENT, BORDER, ON_ACCENT, OUTLINE, RAISED, TEXT, TEXT_MUTED};
use crate::state::LibraryState;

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

    /// The ⋯ menu: Rename, Duplicate and Delete set. Drawn after the rest of
    /// the panel, so it is in front of the picture below the header.
    fn render_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let menu = v_flex()
            .occlude()
            .absolute()
            .top(px(44.))
            .right_0()
            .w(px(180.))
            .p(px(6.))
            .rounded(px(10.))
            .bg(rgb(RAISED))
            .border_1()
            .border_color(rgb(BORDER))
            .child(
                menu_item("rename-set".into(), "Rename".into(), TEXT).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.change(cx, LibraryState::open_or_close_set_menu);
                        this.name.update(cx, |input, cx| input.focus(window, cx));
                    },
                )),
            )
            .child(
                menu_item("duplicate-set".into(), "Duplicate".into(), TEXT).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::duplicate_open_set)),
                ),
            )
            .child(
                menu_item("delete-set".into(), "Delete set".into(), TEXT_MUTED).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::delete_set)),
                ),
            );
        deferred(menu).into_any_element()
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
        let (can_undo, menu_open) = (panel.can_undo(), panel.is_menu_open());
        let totals = self
            .state
            .read(cx)
            .set_view()
            .map(|view| view.totals())
            .unwrap_or_default();
        let send_words = self.state.read(cx).send_words();
        let title = v_flex()
            .flex_1()
            .min_w(px(240.))
            .child(
                div()
                    .text_size(px(look::size::CAPTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_MUTED))
                    .child("SET"),
            )
            .child(
                div()
                    .mb(px(8.))
                    .font_family(look::font::DISPLAY)
                    .text_size(px(look::size::TAG))
                    .font_weight(FontWeight::BOLD)
                    .child(
                        Input::new(&self.name)
                            .appearance(false)
                            .px_0()
                            .font_family(look::font::DISPLAY)
                            .font_weight(FontWeight::BOLD)
                            .text_size(px(look::size::TAG))
                            .line_height(px(look::size::TAG * 1.2))
                            .h(px(look::size::TAG * 1.3))
                            .aria_label("Set name"),
                    ),
            )
            .child(div().text_color(rgb(TEXT_MUTED)).child(totals));
        let actions = h_flex()
            .relative()
            .flex_none()
            .gap(px(8.))
            .child(pill("set-undo", "↶ Undo", can_undo, RAISED, TEXT).on_click(
                cx.listener(|this, _, _, cx| this.change(cx, LibraryState::undo_set_edit)),
            ))
            .child(
                pill("set-send", send_words, true, ACCENT, ON_ACCENT).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::send_set)),
                ),
            )
            .child(pill("set-menu", "⋯", true, RAISED, TEXT).on_click(
                cx.listener(|this, _, _, cx| this.change(cx, LibraryState::open_or_close_set_menu)),
            ))
            .when(menu_open, |actions| actions.child(self.render_menu(cx)));
        h_flex()
            .flex_wrap()
            .items_start()
            .gap(px(16.))
            .child(title)
            .child(actions)
    }
}

/// A rounded button with words; dimmed and inert when not `enabled`.
fn pill(
    id: &'static str,
    words: impl Into<SharedString>,
    enabled: bool,
    fill: look::Rgb,
    ink: look::Rgb,
) -> Stateful<Div> {
    div()
        .id(id)
        .min_h(px(40.))
        .px(px(16.))
        .flex()
        .items_center()
        .rounded(px(20.))
        .bg(rgb(fill))
        .text_size(px(look::size::SMALL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(if enabled { ink } else { OUTLINE }))
        .when(enabled, |button| button.cursor_pointer())
        .child(words.into())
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

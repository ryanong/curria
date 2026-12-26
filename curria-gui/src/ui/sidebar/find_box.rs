//! The box that finds sets, folders and tags by name, and its keys.

use gpui_kit::base::h_flex;
use gpui_kit::base::input::{Escape, MoveDown, MoveUp};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled,
    Window, div, px, rgb, svg, transparent_black,
};

use super::Sidebar;
use crate::look::{self, RAISED, TEXT_MUTED};
use crate::state::LibraryState;
use crate::ui::assets::SEARCH;
use crate::ui::controls::variant;

const HEIGHT: f32 = 34.0;
pub(super) const HINT: &str = "Find a set or tag";

impl Sidebar {
    /// Put the cursor in the box, expanding a collapsed sidebar first.
    pub fn focus_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.read(cx).navigation().is_collapsed() {
            self.change(cx, LibraryState::collapse_or_expand_sidebar);
        }
        // Once the main window has heard of the change, or it takes the keys.
        let find = self.find.clone();
        window.defer(cx, move |window, cx| {
            find.update(cx, |find, cx| find.focus(window, cx));
        });
    }

    pub(super) fn on_find_input(
        &mut self,
        find: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => {
                let typed = find.read(cx).value().to_string();
                self.change(cx, |state| state.find_in_sidebar(typed));
            }
            InputEvent::PressEnter { .. } => {
                self.change(cx, LibraryState::choose_marked_result);
            }
            _ => {}
        }
    }

    /// Empty the box when its words were cleared elsewhere, as by choosing a folder.
    pub(super) fn keep_find_in_step(
        &mut self,
        state: Entity<LibraryState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_cleared = state.read(cx).sidebar_find().is_empty();
        if is_cleared && !self.find.read(cx).value().is_empty() {
            self.find
                .update(cx, |find, cx| find.set_value("", window, cx));
        }
        cx.notify();
    }

    /// Esc clears the box, and leaves it once it is empty.
    fn escape_find(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.read(cx).sidebar_find().is_empty() {
            self.give_back_keys(window, cx);
        } else {
            self.change(cx, LibraryState::clear_sidebar_find);
        }
    }

    pub(super) fn render_find(&self, collapsed: bool, cx: &mut Context<Self>) -> AnyElement {
        if collapsed {
            return Button::new("sidebar-find")
                .custom(variant(transparent_black(), TEXT_MUTED, cx))
                .accessibility_label(HINT)
                .size(px(44.))
                .p_0()
                .on_click(cx.listener(|this, _, window, cx| this.focus_find(window, cx)))
                .child(magnifier())
                .into_any_element();
        }
        h_flex()
            .flex_none()
            .h(px(HEIGHT))
            .mb(px(8.))
            .pl(px(12.))
            .gap(px(6.))
            .rounded(px(HEIGHT / 2.))
            .bg(rgb(RAISED))
            .on_action(cx.listener(Self::escape_find))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| {
                this.change(cx, |state| state.mark_result_beside(true))
            }))
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| {
                this.change(cx, |state| state.mark_result_beside(false))
            }))
            .child(magnifier())
            .child(
                div().flex_1().min_w_0().child(
                    Styled::h(Input::new(&self.find), px(HEIGHT))
                        .aria_label(HINT)
                        .appearance(false)
                        .px_0()
                        .text_size(px(look::size::SMALL)),
                ),
            )
            .into_any_element()
    }
}

fn magnifier() -> impl IntoElement {
    svg()
        .path(SEARCH)
        .flex_none()
        .size(px(16.))
        .text_color(rgb(TEXT_MUTED))
}

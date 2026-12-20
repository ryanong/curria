//! Rename and Delete for the personal tag open in the sidebar. Deleting asks
//! first, because the tag leaves every song and its file's genre.

use gpui_kit::base::h_flex;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{ACCENT, BACKGROUND, OUTLINE, SELECTED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, LibraryState};
use crate::ui::controls::{filled_button, plain_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Idle,
    Renaming,
    ConfirmingDelete,
}

pub struct TagActions {
    state: Entity<LibraryState>,
    name: Entity<InputState>,
    step: Step,
    /// The tag the step belongs to; another tag starts idle.
    tag: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl TagActions {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("New name"));
        let subscriptions = vec![
            cx.observe(&state, |this, _, cx| this.follow_open_tag(cx)),
            cx.subscribe_in(&name, window, Self::on_name_input),
        ];
        Self {
            state,
            name,
            step: Step::Idle,
            tag: None,
            _subscriptions: subscriptions,
        }
    }

    fn open_tag(&self, cx: &Context<Self>) -> Option<String> {
        match self.state.read(cx).navigation().current() {
            Area::PersonalTag(tag) => Some(tag.clone()),
            _ => None,
        }
    }

    fn follow_open_tag(&mut self, cx: &mut Context<Self>) {
        let open = self.open_tag(cx);
        if open != self.tag {
            self.tag = open;
            self.step = Step::Idle;
        }
        cx.notify();
    }

    fn on_name_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::PressEnter { .. } = event {
            self.rename(cx);
        }
    }

    fn start_renaming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tag = self.tag.clone().unwrap_or_default();
        self.name.update(cx, |input, cx| {
            input.set_value(tag, window, cx);
            input.focus(window, cx);
        });
        self.step = Step::Renaming;
        cx.notify();
    }

    fn rename(&mut self, cx: &mut Context<Self>) {
        let to = self.name.read(cx).value().to_string();
        self.state.update(cx, |state, cx| {
            state.rename_open_tag(&to);
            cx.notify();
        });
        self.step = Step::Idle;
        cx.notify();
    }

    fn delete(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.delete_open_tag();
            cx.notify();
        });
        self.step = Step::Idle;
        cx.notify();
    }

    fn go_to(&mut self, step: Step, cx: &mut Context<Self>) {
        self.step = step;
        cx.notify();
    }
}

impl Render for TagActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(tag) = self.tag.clone() else {
            return div();
        };
        let row = h_flex().flex_none().gap(px(10.)).items_center();
        match self.step {
            Step::Idle => div().child(
                row.child(
                    plain_button("rename-tag", "Rename", TEXT_SOFT, cx).on_click(
                        cx.listener(|this, _, window, cx| this.start_renaming(window, cx)),
                    ),
                )
                .child(
                    plain_button("delete-tag", "Delete", TEXT_SOFT, cx).on_click(
                        cx.listener(|this, _, _, cx| this.go_to(Step::ConfirmingDelete, cx)),
                    ),
                ),
            ),
            Step::Renaming => div().child(
                row.child(
                    Input::new(&self.name)
                        .aria_label("New name")
                        .w(px(260.))
                        .border_color(rgb(OUTLINE)),
                )
                .child(
                    filled_button("save-name", "Rename", ACCENT, BACKGROUND, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.rename(cx))),
                )
                .child(
                    plain_button("keep-name", "Cancel", TEXT_MUTED, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.go_to(Step::Idle, cx))),
                ),
            ),
            Step::ConfirmingDelete => div().child(
                row.child(
                    div()
                        .text_color(rgb(TEXT))
                        .child(format!("Delete {tag} from every song and its genre?")),
                )
                .child(
                    filled_button("confirm-delete", "Delete", SELECTED, TEXT, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.delete(cx))),
                )
                .child(
                    plain_button("keep-tag", "Keep it", TEXT_MUTED, cx)
                        .on_click(cx.listener(|this, _, _, cx| this.go_to(Step::Idle, cx))),
                ),
            ),
        }
    }
}

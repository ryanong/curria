//! What can be done to the tag open in the sidebar: Rename and Delete for a
//! personal tag, Adjust and Remove for a sound tag. Deleting asks first,
//! because the user's answers go with the tag.

use gpui_kit::base::h_flex;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Div, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{ACCENT, BACKGROUND, OUTLINE, SELECTED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{Area, LibraryState, TagChange};
use crate::ui::controls::{filled_button, plain_button};

pub struct TagActions {
    state: Entity<LibraryState>,
    name: Entity<InputState>,
    /// The tag whose name is in the field.
    renaming: Option<String>,
    _subscriptions: Vec<Subscription>,
}

impl TagActions {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("New name"));
        let subscriptions = vec![
            cx.observe_in(&state, window, Self::follow_change),
            cx.subscribe_in(&name, window, Self::on_name_input),
        ];
        Self {
            state,
            name,
            renaming: None,
            _subscriptions: subscriptions,
        }
    }

    /// Whoever asked to rename a tag, its name is ready to edit here.
    fn follow_change(
        &mut self,
        state: Entity<LibraryState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let renaming = match state.read(cx).tag_change() {
            TagChange::Renaming(tag) => Some(tag.clone()),
            TagChange::None | TagChange::Deleting(_) => None,
        };
        if renaming != self.renaming {
            self.renaming = renaming.clone();
            if let Some(tag) = renaming {
                self.edit_name(tag, window, cx);
            }
        }
        cx.notify();
    }

    fn edit_name(&self, tag: String, window: &mut Window, cx: &mut Context<Self>) {
        self.name
            .update(cx, |input, cx| input.set_value(tag, window, cx));
        // Once the main window has taken the keys from what held them before.
        let input = self.name.clone();
        window.defer(cx, move |window, cx| {
            input.update(cx, |input, cx| input.focus(window, cx));
        });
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

    fn rename(&self, cx: &mut Context<Self>) {
        let Some(from) = self.renaming.clone() else {
            return;
        };
        let to = self.name.read(cx).value().to_string();
        self.change(cx, |state| state.rename_tag(&from, &to));
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn render_choices(&self, tag: String, cx: &mut Context<Self>) -> Div {
        let renamed = tag.clone();
        actions_row()
            .child(
                plain_button("rename-tag", "Rename", TEXT_SOFT, cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.change(cx, |state| state.start_renaming_tag(renamed.clone()))
                    },
                )),
            )
            .child(
                plain_button("delete-tag", "Delete", TEXT_SOFT, cx).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.change(cx, |state| state.ask_to_delete_tag(tag.clone()))
                    },
                )),
            )
    }

    fn render_sound_choices(&self, cx: &mut Context<Self>) -> Div {
        actions_row()
            .child(
                plain_button("adjust-sound", "Adjust", TEXT_SOFT, cx).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::adjust_sound)),
                ),
            )
            .child(
                plain_button("remove-sound", "Remove", TEXT_SOFT, cx).on_click(
                    cx.listener(|this, _, _, cx| this.change(cx, LibraryState::remove_open_sound)),
                ),
            )
    }

    fn render_renaming(&self, cx: &mut Context<Self>) -> Div {
        actions_row()
            .child(
                Input::new(&self.name)
                    .aria_label("New name")
                    .w(px(260.))
                    .border_color(rgb(OUTLINE)),
            )
            .child(
                filled_button("save-name", "Rename", ACCENT, BACKGROUND, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.rename(cx))),
            )
            .child(self.render_leave("keep-name", "Cancel", cx))
    }

    fn render_deleting(&self, tag: String, cx: &mut Context<Self>) -> Div {
        actions_row()
            .child(
                div()
                    .text_color(rgb(TEXT))
                    .child(format!("Delete {tag} from every song and its genre?")),
            )
            .child(
                filled_button("confirm-delete", "Delete", SELECTED, TEXT, cx).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.change(cx, |state| state.delete_tag(&tag))
                    }),
                ),
            )
            .child(self.render_leave("keep-tag", "Keep it", cx))
    }

    fn render_leave(
        &self,
        id: &'static str,
        words: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        plain_button(id, words, TEXT_MUTED, cx)
            .on_click(cx.listener(|this, _, _, cx| this.change(cx, LibraryState::leave_tag_alone)))
    }
}

fn actions_row() -> Div {
    h_flex().flex_wrap().gap(px(10.)).items_center()
}

impl Render for TagActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let open = match state.navigation().current().clone() {
            Area::PersonalTag(tag) => tag,
            Area::SoundTag(_) => return self.render_sound_choices(cx),
            _ => return div(),
        };
        match state.tag_change().clone() {
            TagChange::None => self.render_choices(open, cx),
            TagChange::Renaming(_) => self.render_renaming(cx),
            TagChange::Deleting(tag) => self.render_deleting(tag, cx),
        }
    }
}

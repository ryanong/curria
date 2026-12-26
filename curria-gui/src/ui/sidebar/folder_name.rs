//! Typing a folder's name, for a new folder or one being renamed.

use curria::sets::FolderId;
use gpui_kit::base::h_flex;
use gpui_kit::base::input::Escape;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _, Styled,
    Window, div, px, rgb,
};

use super::{Icon, Sidebar, icon};
use crate::look::{self, RAISED};
use crate::state::LibraryState;
use crate::ui::assets::FOLDER;

/// Whose name is being typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Naming {
    NewFolder,
    Folder(FolderId),
}

impl Sidebar {
    pub(super) fn start_naming(
        &mut self,
        naming: Naming,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.state.read(cx).navigation().is_collapsed() {
            self.change(cx, LibraryState::collapse_or_expand_sidebar);
        }
        let name = self.present_name(naming, cx);
        self.naming = Some(naming);
        self.folder_name
            .update(cx, |input, cx| input.set_value(name, window, cx));
        // Once a closing menu has handed the keys back, or it takes them.
        let input = self.folder_name.clone();
        window.defer(cx, move |window, cx| {
            input.update(cx, |input, cx| input.focus(window, cx));
        });
        cx.notify();
    }

    fn present_name(&self, naming: Naming, cx: &Context<Self>) -> String {
        let Naming::Folder(id) = naming else {
            return String::new();
        };
        let folders = self.state.read(cx).set_folders();
        folders
            .iter()
            .find(|folder| folder.id == id)
            .map(|folder| folder.name.clone())
            .unwrap_or_default()
    }

    /// Return or leaving the field keeps the name; an empty one changes nothing.
    pub(super) fn on_folder_name(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
            return;
        }
        let Some(naming) = self.naming.take() else {
            return;
        };
        let typed = input.read(cx).value().trim().to_string();
        if !typed.is_empty() && typed != self.present_name(naming, cx) {
            self.change(cx, |state| match naming {
                Naming::NewFolder => state.create_folder(&typed),
                Naming::Folder(folder) => state.rename_folder(folder, &typed),
            });
        }
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.give_back_keys(window, cx);
        }
        cx.notify();
    }

    fn stop_naming(&mut self, _: &Escape, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = None;
        self.give_back_keys(window, cx);
    }

    /// The row whose name is being typed.
    pub(super) fn render_name_field(&self, indent: f32, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .flex_none()
            .gap(px(10.))
            .pl(px(8. + indent))
            .pr(px(8.))
            .py(px(4.))
            .rounded(px(10.))
            .bg(rgb(RAISED))
            .on_action(cx.listener(Self::stop_naming))
            .child(icon(&Icon::Line(FOLDER)))
            .child(
                div().flex_1().min_w_0().child(
                    Styled::h(Input::new(&self.folder_name), px(32.))
                        .aria_label("Folder name")
                        .appearance(false)
                        .px_0()
                        .text_size(px(look::size::BODY)),
                ),
            )
            .into_any_element()
    }
}

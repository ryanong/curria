//! The user's personal tags in the sidebar, each with a right-click menu to
//! rename or delete it on its page.

use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::{AnyElement, Context, Entity, IntoElement as _, TestSupportExt as _, Window};

use super::Sidebar;
use super::shelf::change;
use crate::state::LibraryState;

impl Sidebar {
    pub(super) fn personal_tag_rows(
        &self,
        tags: Vec<String>,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let entries = self.personal_tags(tags.clone(), cx);
        tags.into_iter()
            .zip(entries)
            .map(|(tag, entry)| {
                self.row(entry, collapsed, cx)
                    .test_support()
                    .context_menu(menu_of(tag, self.state.clone()))
                    .into_any_element()
            })
            .collect()
    }
}

fn menu_of(
    tag: String,
    state: Entity<LibraryState>,
) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| {
        menu.item(tag_item(
            "Rename",
            &tag,
            &state,
            LibraryState::start_renaming_tag,
        ))
        .item(tag_item(
            "Delete tag",
            &tag,
            &state,
            LibraryState::ask_to_delete_tag,
        ))
    }
}

fn tag_item(
    words: &'static str,
    tag: &str,
    state: &Entity<LibraryState>,
    start: fn(&mut LibraryState, String),
) -> PopupMenuItem {
    let (tag, state) = (tag.to_string(), state.clone());
    PopupMenuItem::new(words).on_click(move |_, window, cx| {
        let (tag, state) = (tag.clone(), state.clone());
        // The closing menu hands the keys back first, or it would take them
        // from the name.
        window.defer(cx, move |_, cx| {
            change(&state, cx, |state| start(state, tag))
        });
    })
}

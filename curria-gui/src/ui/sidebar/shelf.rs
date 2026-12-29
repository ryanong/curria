//! Sets and folders in the sidebar: opened, expanded, dragged and moved.

use std::any::Any;

use curria::sets::{FolderId, SetFolder, SetId};
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::menu::{ContextMenuExt as _, PopupMenu, PopupMenuItem};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Stateful, StatefulInteractiveElement as _,
    Styled as _, TestSupportExt as _, WeakEntity, Window, div, prelude::FluentBuilder as _, px,
    rgb, svg, transparent_black,
};

use super::folder_name::Naming;
use super::{Entry, Icon, Make, Sidebar};
use crate::look::{ACCENT, TEXT, TEXT_MUTED};
use crate::state::{FoundSet, LibraryState, MoveTarget, ShelfRow, Shelved};
use crate::ui::assets::{BACK, FOLDED, FOLDER, SET, UNFOLDED};
use crate::ui::controls::{plain_button, variant};
use crate::ui::set_drag::DragPreview;

/// How much further in each expanded folder's contents are.
const INDENT: f32 = 14.0;
/// Past this depth rows stop moving in, so names keep some room.
const DEEPEST_INDENT: usize = 5;
const ARROW: f32 = 24.0;
const MENU_HEIGHT: f32 = 320.0;

/// A set or folder carried to another folder.
#[derive(Clone)]
struct DraggedShelved {
    item: Shelved,
    name: SharedString,
}

impl Sidebar {
    pub(super) fn shelf_rows(
        &self,
        rows: Vec<ShelfRow>,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        rows.into_iter()
            .map(|row| self.shelf_row(row, collapsed, cx))
            .collect()
    }

    fn shelf_row(&self, row: ShelfRow, collapsed: bool, cx: &mut Context<Self>) -> AnyElement {
        let indent = row.depth.min(DEEPEST_INDENT) as f32 * INDENT;
        let arrow = match row.item {
            Shelved::Folder(folder) if !collapsed => {
                Some(self.render_arrow(folder, &row.name, row.is_expanded, cx))
            }
            _ => None,
        };
        let entry = Entry {
            indent,
            ..shelved_entry(row.item, row.name)
        };
        self.movable_row(row.item, entry, arrow, collapsed, cx)
    }

    /// A found set or folder, over the folders it is in.
    pub(super) fn found_row(&self, found: FoundSet, cx: &mut Context<Self>) -> AnyElement {
        let entry = Entry {
            under: found.path,
            ..shelved_entry(found.item, found.name)
        };
        self.movable_row(found.item, entry, None, false, cx)
    }

    fn movable_row(
        &self,
        item: Shelved,
        entry: Entry,
        arrow: Option<AnyElement>,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Shelved::Folder(folder) = item
            && self.naming == Some(Naming::Folder(folder))
        {
            return self.render_name_field(entry.indent, cx);
        }
        let dragged = DraggedShelved {
            item,
            name: entry.words.clone().into(),
        };
        let row = self
            .row(entry, collapsed, cx)
            .children(arrow)
            .on_drag(dragged, |dragged, _, _, cx| {
                cx.new(|_| DragPreview::of(dragged.name.clone()))
            });
        let row = match item {
            Shelved::Folder(folder) => self.takes_drops(row, Some(folder), cx),
            Shelved::Set(_) => row,
        };
        row.test_support()
            .context_menu(self.menu_of(item, cx))
            .into_any_element()
    }

    /// Shows or hides a folder's contents under it, without opening it.
    fn render_arrow(
        &self,
        folder: FolderId,
        name: &str,
        is_expanded: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (path, action) = if is_expanded {
            (UNFOLDED, "Hide what is in")
        } else {
            (FOLDED, "Show what is in")
        };
        Button::new(SharedString::from(format!("expand-{}", folder.0)))
            .custom(variant(transparent_black(), TEXT_MUTED, cx))
            .accessibility_label(format!("{action} {name}"))
            .flex_none()
            .size(px(ARROW))
            .p_0()
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.change(cx, |state| state.expand_or_fold(folder));
            }))
            .child(svg().path(path).size(px(16.)).text_color(rgb(TEXT_MUTED)))
            .into_any_element()
    }

    // ── Dragging ────────────────────────────────────────────────────────

    /// Take sets and folders dropped here into `into`, marked while one that
    /// can go there is over it.
    pub(super) fn takes_drops(
        &self,
        target: Stateful<Div>,
        into: Option<FolderId>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        self.takes_dropped(
            target,
            move |state, item| state.can_move(item, into),
            move |state, item| state.move_in_sidebar(item, into),
            cx,
        )
    }

    fn takes_dropped(
        &self,
        target: Stateful<Div>,
        can_take: impl Fn(&LibraryState, Shelved) -> bool + 'static,
        take: impl Fn(&mut LibraryState, Shelved) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let state = self.state.clone();
        target
            .can_drop(move |dragged: &dyn Any, _, cx: &mut App| {
                dragged
                    .downcast_ref::<DraggedShelved>()
                    .is_some_and(|dragged| can_take(state.read(cx), dragged.item))
            })
            .drag_over::<DraggedShelved>(|style, _, _, _| {
                style.border_color(rgb(ACCENT)).text_color(rgb(TEXT))
            })
            .on_drop(cx.listener(move |this, dragged: &DraggedShelved, _, cx| {
                this.change(cx, |state| take(state, dragged.item));
            }))
    }

    // ── A folder on its own ─────────────────────────────────────────────

    pub(super) fn render_folder(
        &self,
        folder: SetFolder,
        rows: Vec<ShelfRow>,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let is_empty = rows.is_empty() && self.naming != Some(Naming::NewFolder);
        let rows = self.shelf_rows(rows, collapsed, cx);
        v_flex()
            .flex_1()
            .min_h_0()
            .gap(px(2.))
            .child(self.render_folder_title(&folder, collapsed, cx))
            .children(self.new_folder_field(cx))
            .child(
                self.scrolling_list(cx)
                    .children(rows)
                    .when(is_empty && !collapsed, |list| {
                        list.child(self.render_empty_folder(cx))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn new_folder_field(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        (self.naming == Some(Naming::NewFolder)).then(|| self.render_name_field(0., cx))
    }

    /// Back, then the folder's name, which takes what is dropped on it up one.
    fn render_folder_title(
        &self,
        folder: &SetFolder,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let back = Button::new("leave-folder")
            .custom(variant(transparent_black(), TEXT_MUTED, cx))
            .accessibility_label(format!("Back from {}", folder.name))
            .flex_none()
            .size(px(if collapsed { 44. } else { 28. }))
            .p_0()
            .on_click(cx.listener(|this, _, _, cx| this.change(cx, LibraryState::leave_folder)))
            .child(svg().path(BACK).size(px(18.)).text_color(rgb(TEXT_MUTED)));
        if collapsed {
            return back.into_any_element();
        }
        if self.naming == Some(Naming::Folder(folder.id)) {
            return self.render_name_field(0., cx);
        }
        let title = h_flex()
            .id("folder-title")
            .flex_none()
            .gap(px(4.))
            .px(px(3.))
            .py(px(3.))
            .rounded(px(10.))
            .border_1()
            .border_color(transparent_black())
            .child(back)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT))
                    .child(folder.name.clone()),
            )
            .child(self.render_new_folder(cx))
            .child(self.render_make(Make::Set, cx));
        self.takes_dropped(
            title,
            LibraryState::can_move_up,
            LibraryState::move_up_one_folder,
            cx,
        )
        .test_support()
        .context_menu(self.menu_of(Shelved::Folder(folder.id), cx))
        .into_any_element()
    }

    fn render_empty_folder(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        v_flex()
            .px(px(8.))
            .pt(px(8.))
            .items_start()
            .text_color(rgb(TEXT_MUTED))
            .child("This folder is empty.")
            .child(
                plain_button("new-set-here", "New set", TEXT, cx)
                    .px_0()
                    .on_click(
                        cx.listener(|this, _, _, cx| this.change(cx, LibraryState::create_set)),
                    ),
            )
    }

    // ── The right-click menu ────────────────────────────────────────────

    fn menu_of(
        &self,
        item: Shelved,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static + use<>
    {
        let (state, sidebar) = (self.state.clone(), cx.weak_entity());
        move |menu, window, cx| {
            let targets = state.read(cx).move_targets(item);
            let mover = state.clone();
            let menu = menu.submenu("Move to folder", window, cx, move |menu, _, _| {
                let menu = menu.scrollable(true).max_h(px(MENU_HEIGHT));
                targets.iter().fold(menu, |menu, target| {
                    menu.item(move_item(item, target, mover.clone()))
                })
            });
            match item {
                Shelved::Folder(folder) => menu
                    .item(rename_item(folder, sidebar.clone()))
                    .item(delete_item(folder, state.clone())),
                Shelved::Set(set) => menu.item(duplicate_item(set, state.clone())),
            }
        }
    }
}

fn shelved_entry(item: Shelved, name: String) -> Entry {
    let path = match item {
        Shelved::Folder(_) => FOLDER,
        Shelved::Set(_) => SET,
    };
    Entry::new(item.into(), name, Icon::Line(path))
}

fn move_item(item: Shelved, target: &MoveTarget, state: Entity<LibraryState>) -> PopupMenuItem {
    let into = target.folder;
    PopupMenuItem::new(target.words.clone())
        .checked(target.is_here)
        .on_click(move |_, _, cx| {
            change(&state, cx, |state| state.move_in_sidebar(item, into));
        })
}

fn rename_item(folder: FolderId, sidebar: WeakEntity<Sidebar>) -> PopupMenuItem {
    PopupMenuItem::new("Rename").on_click(move |_, window, cx| {
        let sidebar = sidebar.clone();
        // The closing menu hands the keys back first, or it would take them
        // from the name.
        window.defer(cx, move |window, cx| {
            if let Some(sidebar) = sidebar.upgrade() {
                sidebar.update(cx, |sidebar, cx| {
                    sidebar.start_naming(Naming::Folder(folder), window, cx)
                });
            }
        });
    })
}

fn duplicate_item(set: SetId, state: Entity<LibraryState>) -> PopupMenuItem {
    PopupMenuItem::new("Duplicate").on_click(move |_, _, cx| {
        change(&state, cx, |state| state.duplicate_set(set));
    })
}

fn delete_item(folder: FolderId, state: Entity<LibraryState>) -> PopupMenuItem {
    PopupMenuItem::new("Delete folder").on_click(move |_, _, cx| {
        change(&state, cx, |state| state.delete_folder(folder));
    })
}

pub(super) fn change(
    state: &Entity<LibraryState>,
    cx: &mut App,
    change: impl FnOnce(&mut LibraryState),
) {
    state.update(cx, |state, cx| {
        change(state);
        cx.notify();
    });
}

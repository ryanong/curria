//! "Also watching": folders read alongside the home library, and adding one.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement as _, PathPromptOptions,
    Render, SharedString, Styled as _, Subscription, Window, div, px, rgb,
};

use curria::WatchedFolder;

use crate::look::{self, RAISED, TEXT_MUTED, TEXT_SOFT};
use crate::state::{LibraryState, songs, tilde};
use crate::ui::controls::plain_button;

pub struct WatchedFoldersList {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

impl WatchedFoldersList {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    /// Ask for a folder, then watch it and read it.
    fn add_folder(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Watch".into()),
        });
        let state = self.state.clone();
        cx.spawn(async move |_, cx| {
            let Ok(Ok(Some(mut folders))) = answer.await else {
                return;
            };
            let Some(folder) = folders.pop() else {
                return;
            };
            state.update(cx, |state, cx| {
                state.watch_folder(folder);
                cx.notify();
            });
        })
        .detach();
    }

    fn render_folder(&self, folder: &WatchedFolder, cx: &mut Context<Self>) -> AnyElement {
        let path = folder.path.clone();
        let shown = tilde(&folder.path);
        let state_words = if folder.found {
            "up to date"
        } else {
            "not found"
        };
        let remove = plain_button(
            SharedString::from(format!("unwatch-{path}")),
            "−",
            TEXT_MUTED,
            cx,
        )
        .accessibility_label(format!("Stop watching {shown}"))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.unwatch_folder(path.clone());
                cx.notify();
            })
        }));
        h_flex()
            .gap(px(12.))
            .min_h(px(56.))
            .px(px(16.))
            .rounded(px(12.))
            .bg(rgb(RAISED))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(shown),
                    )
                    .child(
                        div()
                            .text_size(px(look::size::SMALL))
                            .text_color(rgb(TEXT_MUTED))
                            .child(format!("{} · folder", songs(folder.songs))),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_SOFT))
                    .child(state_words),
            )
            .child(remove)
            .into_any_element()
    }
}

impl Render for WatchedFoldersList {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let folders = self.state.read(cx).sources().watched_folders().to_vec();
        let rows: Vec<_> = folders
            .iter()
            .map(|folder| self.render_folder(folder, cx))
            .collect();
        let add = plain_button("add-source", "+ Add a source", TEXT_SOFT, cx)
            .px_0()
            .on_click(cx.listener(|this, _, _, cx| this.add_folder(cx)));
        v_flex()
            .gap(px(8.))
            .children((!rows.is_empty()).then(|| {
                div()
                    .text_size(px(look::size::SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(TEXT_MUTED))
                    .child("ALSO WATCHING")
            }))
            .children(rows)
            .child(h_flex().child(add))
    }
}

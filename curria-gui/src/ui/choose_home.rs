use std::path::{Path, PathBuf};

use gpui_kit::base::{Disableable as _, h_flex, v_flex};
use gpui_kit::{
    Context, Entity, IntoElement, ParentElement as _, PathPromptOptions, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{BACKGROUND, SELECTED, TEXT, TEXT_MUTED};
use crate::state::LibraryState;
use crate::ui::controls::filled_button;
use crate::ui::words::section;

/// Choosing the music library curria keeps in step with, while there is none.
pub struct ChooseHomePanel {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

impl ChooseHomePanel {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    /// Ask for a folder, and hand it to `pick` unless the user backs out.
    fn pick_folder(
        &self,
        pick: impl FnOnce(&mut LibraryState, PathBuf) + 'static,
        cx: &mut Context<Self>,
    ) {
        let answer = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose".into()),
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
                pick(state, folder);
                cx.notify();
            });
        })
        .detach();
    }

    fn render_folder(
        &self,
        id: &'static str,
        name: &'static str,
        folder: Option<&Path>,
        pick: fn(&mut LibraryState, PathBuf),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chosen = folder.map_or("not chosen yet".into(), |folder| {
            folder.display().to_string()
        });
        h_flex()
            .gap(px(16.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(name)
                    .child(div().truncate().text_color(rgb(TEXT_MUTED)).child(chosen)),
            )
            .child(
                filled_button(id, "Choose…", SELECTED, TEXT, cx)
                    .accessibility_label(format!("Choose the folder of {name}"))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_folder(pick, cx))),
            )
    }
}

impl Render for ChooseHomePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let folders = self.state.read(cx).sources().folders().clone();
        let both_chosen = folders.music.is_some() && folders.playlists.is_some();
        v_flex()
            .gap(px(32.))
            .child(section(
                "Choose your music library",
                "Curria can follow the library you already have, and make playlists and update \
                 genres in it once you approve them. Songs in Curria that are not in it are hidden, and keep their \
                 tags.",
            ))
            .child(
                v_flex()
                    .gap(px(12.))
                    .items_start()
                    .child("Rekordbox or Traktor on this computer")
                    .child(
                        h_flex()
                            .gap(px(12.))
                            .child(
                                filled_button(
                                    "use-rekordbox",
                                    "Use Rekordbox",
                                    TEXT,
                                    BACKGROUND,
                                    cx,
                                )
                                .on_click(cx.listener(
                                    |this, _, _, cx| {
                                        this.state.update(cx, |state, _| state.choose_rekordbox())
                                    },
                                )),
                            )
                            .child(
                                filled_button("use-traktor", "Use Traktor", TEXT, BACKGROUND, cx)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.state.update(cx, |state, _| state.choose_traktor())
                                    })),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap(px(12.))
                    .child("Or a folder of playlists (M3U files)")
                    .child(self.render_folder(
                        "pick-music",
                        "Music",
                        folders.music.as_deref(),
                        LibraryState::pick_music_folder,
                        cx,
                    ))
                    .child(self.render_folder(
                        "pick-playlists",
                        "Playlists",
                        folders.playlists.as_deref(),
                        LibraryState::pick_playlist_folder,
                        cx,
                    ))
                    .child(
                        h_flex().child(
                            filled_button(
                                "use-folders",
                                "Use these folders",
                                if both_chosen { TEXT } else { SELECTED },
                                if both_chosen { BACKGROUND } else { TEXT_MUTED },
                                cx,
                            )
                            .disabled(!both_chosen)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.update(cx, |state, _| state.choose_folders())
                            })),
                        ),
                    ),
            )
    }
}

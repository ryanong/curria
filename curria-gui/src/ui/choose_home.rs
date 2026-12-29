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

impl ChooseHomePanel {
    /// Whether this Mac has a Music library to offer.
    fn apple_music_found(&self, cx: &Context<Self>) -> bool {
        cfg!(feature = "apple-music")
            && self
                .state
                .read(cx)
                .sources()
                .standing()
                .is_some_and(|standing| standing.apple_music_found)
    }

    fn render_dj_apps(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let rekordbox = cfg!(feature = "rekordbox").then(|| {
            filled_button("use-rekordbox", "Use Rekordbox", TEXT, BACKGROUND, cx).on_click(
                cx.listener(|this, _, _, cx| {
                    this.state.update(cx, |state, _| state.choose_rekordbox())
                }),
            )
        });
        let traktor = cfg!(feature = "traktor").then(|| {
            filled_button("use-traktor", "Use Traktor", TEXT, BACKGROUND, cx).on_click(cx.listener(
                |this, _, _, cx| this.state.update(cx, |state, _| state.choose_traktor()),
            ))
        });
        let apple_music = self.apple_music_found(cx).then(|| {
            filled_button("use-apple-music", "Use Apple Music", TEXT, BACKGROUND, cx).on_click(
                cx.listener(|this, _, _, cx| {
                    this.state.update(cx, |state, _| state.choose_apple_music())
                }),
            )
        });
        v_flex()
            .gap(px(12.))
            .items_start()
            .child("A music app on this computer")
            .child(
                h_flex()
                    .gap(px(12.))
                    .children(rekordbox)
                    .children(traktor)
                    .children(apple_music),
            )
    }

    fn render_playlist_folders(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let folders = self.state.read(cx).sources().folders().clone();
        let both_chosen = folders.music.is_some() && folders.playlists.is_some();
        v_flex()
            .gap(px(12.))
            .child("A folder of playlists (M3U files)")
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
            )
    }
}

impl Render for ChooseHomePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let any_app =
            cfg!(feature = "rekordbox") || cfg!(feature = "traktor") || self.apple_music_found(cx);
        let dj_apps = any_app.then(|| self.render_dj_apps(cx));
        let playlist_folders =
            cfg!(feature = "playlist-files").then(|| self.render_playlist_folders(cx));
        v_flex()
            .gap(px(32.))
            .child(section(
                "Choose your music library",
                "Curria can follow the library you already have, and make playlists and update \
                 genres in it once you approve them. Songs in Curria that are not in it are left out, and keep their \
                 tags.",
            ))
            .children(dj_apps)
            .children(playlist_folders)
    }
}

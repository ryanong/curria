use curria::{ExistingExamples, HomePlaylistEntry};
use gpui_kit::base::{StyledExt as _, h_flex, v_flex};
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    div,
};

use crate::state::{LibraryState, PendingDecision};

/// The home library's playlists, with controls to train a label from one
/// and to create a new one.
pub struct PlaylistsPanel {
    state: Entity<LibraryState>,
    new_playlist_name: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl PlaylistsPanel {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_playlist_name =
            cx.new(|cx| InputState::new(window, cx).placeholder("New playlist name"));
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&new_playlist_name, window, Self::on_name_input),
        ];
        Self {
            state,
            new_playlist_name,
            _subscriptions: subscriptions,
        }
    }

    fn on_name_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::PressEnter { .. } = event {
            self.create_playlist(window, cx);
        }
    }

    fn create_playlist(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_playlist_name.read(cx).value().to_string();
        self.state
            .update(cx, |state, _| state.create_playlist(name));
        self.new_playlist_name
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    fn render_new_playlist(&self, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .gap_2()
            .px_2()
            .pb_2()
            .child(div().flex_1().child(Input::new(&self.new_playlist_name)))
            .child(
                Button::new("new-playlist")
                    .label("New playlist")
                    .on_click(cx.listener(|this, _, window, cx| this.create_playlist(window, cx))),
            )
            .into_any_element()
    }

    fn render_entry(
        &self,
        ix: usize,
        entry: &HomePlaylistEntry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let action = match &entry.training_label {
            Some(label) => {
                let label = label.clone();
                Button::new(("unmark", ix))
                    .label("Unmark")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let label = label.clone();
                        this.state
                            .update(cx, |state, _| state.unmark_playlist(label));
                    }))
            }
            None => {
                let playlist = entry.id.clone();
                Button::new(("mark", ix))
                    .label("Train")
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let playlist = playlist.clone();
                        this.state
                            .update(cx, |state, _| state.mark_playlist(playlist, None));
                    }))
            }
        };
        let detail = match &entry.training_label {
            Some(label) => format!("{} tracks · trains '{label}'", entry.members),
            None => format!("{} tracks", entry.members),
        };

        h_flex()
            .gap_2()
            .px_2()
            .py_1()
            .child(
                v_flex()
                    .flex_1()
                    .overflow_hidden()
                    .child(div().truncate().child(entry.path.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(detail),
                    ),
            )
            .child(action)
            .into_any_element()
    }

    fn render_decision(&self, decision: &PendingDecision, cx: &mut Context<Self>) -> AnyElement {
        let choose = |existing: ExistingExamples| {
            let playlist = decision.playlist.clone();
            cx.listener(move |this, _, _, cx| {
                let playlist = playlist.clone();
                this.state
                    .update(cx, |state, _| state.mark_playlist(playlist, Some(existing)));
            })
        };
        v_flex()
            .gap_2()
            .p_2()
            .border_1()
            .border_color(cx.theme().border)
            .child(format!(
                "'{}' already has {} positive examples outside this playlist.",
                decision.label, decision.outside
            ))
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        Button::new("add-to-playlist")
                            .primary()
                            .label("Add them to the playlist")
                            .on_click(choose(ExistingExamples::AddToPlaylist)),
                    )
                    .child(
                        Button::new("withdraw")
                            .label("Withdraw them")
                            .on_click(choose(ExistingExamples::Withdraw)),
                    ),
            )
            .into_any_element()
    }
}

impl Render for PlaylistsPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let playlists = self.state.read(cx).playlists();
        let decision = playlists.decision().cloned();
        let unavailable = playlists.unavailable().map(str::to_string);
        let entries = playlists.entries().to_vec();

        let decision = decision.map(|decision| self.render_decision(&decision, cx));
        let entries: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(ix, entry)| self.render_entry(ix, entry, cx))
            .collect();

        v_flex()
            .size_full()
            .child(
                h_flex()
                    .p_2()
                    .justify_between()
                    .child(div().font_semibold().child("Playlists"))
                    .child(
                        Button::new("refresh-playlists")
                            .ghost()
                            .label("Refresh")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.state.update(cx, |state, _| state.refresh_playlists())
                            })),
                    ),
            )
            .child(self.render_new_playlist(cx))
            .children(decision)
            .children(unavailable.map(|reason| {
                div()
                    .p_2()
                    .text_color(cx.theme().muted_foreground)
                    .child(reason)
            }))
            .child(
                div()
                    .id("playlist-entries")
                    .flex_1()
                    .overflow_y_scroll()
                    .children(entries),
            )
    }
}

//! First launch: no songs and no music library, so the Library offers to
//! bring music in.

use gpui_kit::base::{Disableable as _, h_flex, v_flex};
use gpui_kit::{
    Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, Styled as _,
    Subscription, Window, div, px, rgb,
};

use crate::look::{self, ACCENT, ON_ACCENT, SELECTED, SURFACE, TEXT_MUTED, TEXT_SOFT};
use crate::state::LibraryState;
use crate::ui::controls::filled_button;
use crate::ui::words::headline;

pub struct WelcomePanel {
    state: Entity<LibraryState>,
    _state_changes: Subscription,
}

/// One place music can come from.
struct Source {
    id: &'static str,
    name: &'static str,
    status: &'static str,
    available: bool,
    choose: fn(&mut LibraryState),
}

impl WelcomePanel {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            _state_changes: state_changes,
        }
    }

    /// The places this build can bring music in from.
    fn sources(&self, cx: &Context<Self>) -> Vec<Source> {
        let standing = self.state.read(cx).sources().standing();
        let rekordbox = standing.is_some_and(|standing| standing.rekordbox_found);
        let traktor = standing.is_some_and(|standing| standing.traktor_found);
        let apple_music = standing.is_some_and(|standing| standing.apple_music_found);
        let apps = [
            cfg!(feature = "rekordbox").then(|| {
                dj_app(
                    "bring-rekordbox",
                    "Rekordbox",
                    rekordbox,
                    LibraryState::choose_rekordbox,
                )
            }),
            cfg!(feature = "traktor").then(|| {
                dj_app(
                    "bring-traktor",
                    "Traktor",
                    traktor,
                    LibraryState::choose_traktor,
                )
            }),
            // Only offered where a Music library is found.
            (cfg!(feature = "apple-music") && apple_music).then(|| {
                dj_app(
                    "bring-apple-music",
                    "Apple Music",
                    apple_music,
                    LibraryState::choose_apple_music,
                )
            }),
        ];
        let folder = Source {
            id: "bring-folder",
            name: "A folder",
            status: "Any music folder",
            available: true,
            choose: LibraryState::bring_in_a_folder,
        };
        apps.into_iter().flatten().chain([folder]).collect()
    }

    fn render_source(&self, source: Source, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let choose = source.choose;
        let (fill, ink) = if source.available {
            (ACCENT, ON_ACCENT)
        } else {
            (SELECTED, TEXT_MUTED)
        };
        v_flex()
            .w(px(240.))
            .gap(px(12.))
            .p(px(20.))
            .rounded(px(16.))
            .bg(rgb(SURFACE))
            .child(
                div()
                    .text_size(px(look::size::SECTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(source.name),
            )
            .child(div().text_color(rgb(TEXT_MUTED)).child(source.status))
            .child(
                filled_button(source.id, "Bring in", fill, ink, cx)
                    .accessibility_label(format!("Bring in music from {}", source.name))
                    .disabled(!source.available)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.state.update(cx, |state, cx| {
                            choose(state);
                            cx.notify();
                        })
                    })),
            )
    }
}

fn dj_app(
    id: &'static str,
    name: &'static str,
    found: bool,
    choose: fn(&mut LibraryState),
) -> Source {
    Source {
        id,
        name,
        status: if found {
            "Found on this computer"
        } else {
            "Not found on this computer"
        },
        available: found,
        choose,
    }
}

impl Render for WelcomePanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards: Vec<_> = self
            .sources(cx)
            .into_iter()
            .map(|source| self.render_source(source, cx))
            .collect();
        v_flex()
            .gap(px(24.))
            .pt(px(48.))
            .child(headline(
                "Bring in your music".into(),
                look::size::SOURCES_HEADLINE,
            ))
            .child(
                div()
                    .max_w(px(540.))
                    .text_size(px(look::size::TITLE))
                    .text_color(rgb(TEXT_SOFT))
                    .child(
                        "Curria reads your DJ library, learns the tags you already use, and \
                         helps you tag new music.",
                    ),
            )
            .child(h_flex().flex_wrap().gap(px(16.)).children(cards))
            .child(
                div()
                    .text_color(rgb(TEXT_MUTED))
                    .child("Nothing changes in your DJ app until you say so."),
            )
    }
}

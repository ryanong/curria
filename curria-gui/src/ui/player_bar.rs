use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::Button;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FocusHandle, FontFeatures, FontWeight,
    IntoElement, ParentElement as _, Render, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::look::{self, BACKGROUND, PAGE_MARGIN, SURFACE, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::{LibraryState, Loaded, TrackRow};
use crate::ui::controls::PlayButton;
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::sound_controls::SoundControls;
use crate::ui::tag_chip::tag_chip;

/// The song that is loaded: its shape, its tags and the sound it plays with.
pub struct PlayerBar {
    state: Entity<LibraryState>,
    sound: Entity<SoundControls>,
    _subscription: Subscription,
}

impl PlayerBar {
    /// `keys_go_back_to` is the main window.
    pub fn new(
        state: Entity<LibraryState>,
        keys_go_back_to: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let sound = cx.new(|cx| SoundControls::new(state.clone(), keys_go_back_to, window, cx));
        let subscription = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            sound,
            _subscription: subscription,
        }
    }

    pub fn is_choosing_output(&self, cx: &App) -> bool {
        self.sound.read(cx).is_choosing_output()
    }

    fn render_play_button(&self, title: &str, cx: &mut Context<Self>) -> Button {
        let playing = self.state.read(cx).player().is_playing();
        PlayButton {
            playing,
            diameter: 56.0,
            icon: 20.0,
            fill: TEXT,
            ink: BACKGROUND,
        }
        .render("player-play", title, cx)
        .on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.toggle_playback();
                cx.notify();
            })
        }))
    }

    fn render_shape(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let state = self.state.clone();
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.play_loaded(fraction);
                cx.notify();
            })
        });
        let shape = IntensityShape {
            intensity: row.intensity,
            played: self.state.read(cx).player().playhead(row.id),
            progress: Progress::Dimmed,
            height: 44.0,
            on_pick: Some(on_pick),
        };
        div()
            .flex_1()
            .min_w(px(160.))
            .h(px(44.))
            .child(shape.render("player-shape"))
            .into_any_element()
    }

    /// The song's shape between the time reached and its length.
    fn render_progress(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let loaded = self.state.read(cx).player().loaded();
        let time = loaded.map(Loaded::time_words).unwrap_or_default();
        let length = loaded.and_then(Loaded::length_words);
        h_flex()
            .flex_1()
            .gap(px(12.))
            .child(time_reached(time, length.clone()))
            .child(self.render_shape(row, cx))
            .children(length.map(|length| figures().child(length)))
            .into_any_element()
    }

    fn render_key_and_tempo(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let key = self.state.read(cx).key_words(row.id, row.key.as_ref());
        let words: Vec<String> = [key, row.tempo.short_with_unit()]
            .into_iter()
            .filter(|words| !words.is_empty())
            .collect();
        div()
            .flex_none()
            .text_color(rgb(TEXT_SOFT))
            .child(words.join(" · "))
            .into_any_element()
    }

    fn render_tags(&self, row: &TrackRow, cx: &App) -> Vec<AnyElement> {
        let colours = self.state.read(cx).tag_colours();
        row.tags
            .iter()
            .map(|tag| tag_chip(tag, colours.of(&tag.name)).into_any_element())
            .collect()
    }

    fn render_song(&self, row: TrackRow, cx: &mut Context<Self>) -> AnyElement {
        h_flex()
            .flex_wrap()
            .gap_x(px(24.))
            .gap_y(px(14.))
            .child(self.render_play_button(&row.title, cx))
            .child(
                v_flex()
                    .w(px(220.))
                    .flex_none()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(look::size::TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(row.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_color(rgb(TEXT_MUTED))
                            .child(row.artist.clone()),
                    ),
            )
            .child(self.render_key_and_tempo(&row, cx))
            .child(self.render_progress(&row, cx))
            .child(self.sound.clone())
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(self.render_tags(&row, cx)),
            )
            .into_any_element()
    }
}

fn figures() -> Div {
    div()
        .flex_none()
        .font_features(FontFeatures(Arc::new(vec![("tnum".into(), 1)])))
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_SOFT))
}

/// As wide as the length from the start, so the shape stays put as the time
/// gains a figure.
fn time_reached(time: String, length: Option<String>) -> impl IntoElement {
    figures()
        .relative()
        .child(
            div()
                .invisible()
                .child(length.unwrap_or_else(|| time.clone())),
        )
        .child(div().absolute().top_0().right_0().child(time))
}

impl Render for PlayerBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.state.read(cx).playing_row() {
            Some(row) => self.render_song(row, cx),
            None => h_flex()
                .h(px(56.))
                .text_color(rgb(TEXT_MUTED))
                .child("Choose a song to play")
                .into_any_element(),
        };
        div()
            .flex_none()
            .px(px(PAGE_MARGIN))
            .py(px(18.))
            .bg(rgb(SURFACE))
            .text_color(rgb(TEXT))
            .child(body)
    }
}

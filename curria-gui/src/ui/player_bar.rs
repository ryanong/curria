use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, Window, div, px, rgb,
};

use crate::look::{
    self, ACCENT, BACKGROUND, BORDER, ON_ACCENT, ON_PARTLY, PAGE_MARGIN, PARTLY, SURFACE, TEXT,
    TEXT_MUTED, TEXT_SOFT,
};
use crate::state::{Answer, LibraryState, TrackRow};
use crate::ui::controls::{PlayButton, filled_button, outlined_button, plain_button};
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::tag_chip::tag_chip;

/// The song that is loaded: its shape and tags, what curria suggests for it,
/// and a way to add a tag.
pub struct PlayerBar {
    state: Entity<LibraryState>,
    new_tag: Entity<InputState>,
    adding_tag: bool,
    _subscriptions: Vec<Subscription>,
}

impl PlayerBar {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_tag = cx.new(|cx| InputState::new(window, cx).placeholder("Tag name"));
        let subscriptions = vec![
            cx.observe(&state, |_, _, cx| cx.notify()),
            cx.subscribe_in(&new_tag, window, Self::on_tag_input),
        ];
        Self {
            state,
            new_tag,
            adding_tag: false,
            _subscriptions: subscriptions,
        }
    }

    fn on_tag_input(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let InputEvent::PressEnter { .. } = event {
            self.add_typed_tag(window, cx);
        }
    }

    fn start_adding_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding_tag = true;
        self.new_tag.update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn add_typed_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.new_tag.read(cx).value().to_string();
        self.adding_tag = false;
        self.new_tag
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.state.update(cx, |state, cx| {
            state.add_tag_to_playing(&typed);
            cx.notify();
        });
    }

    fn answer(&self, answer: Answer, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.answer_suggestion(answer);
            cx.notify();
        });
    }

    fn rate_buttons(&self, cx: &mut Context<Self>) -> Vec<Button> {
        [
            ("No", Answer::No, BORDER, TEXT),
            ("Partly", Answer::Partly, PARTLY, ON_PARTLY),
            ("Yes", Answer::Yes, ACCENT, ON_ACCENT),
        ]
        .into_iter()
        .map(|(label, answer, fill, ink)| {
            filled_button(label, label, fill, ink, cx)
                .on_click(cx.listener(move |this, _, _, cx| this.answer(answer, cx)))
        })
        .collect()
    }

    fn render_question(&self, row: &TrackRow, cx: &mut Context<Self>) -> Option<AnyElement> {
        let question = row.question()?;
        Some(
            h_flex()
                .flex_none()
                .gap(px(10.))
                .child(div().ml_2().whitespace_nowrap().child(question))
                .children(self.rate_buttons(cx))
                .into_any_element(),
        )
    }

    fn render_undo(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let last = self.state.read(cx).last_rating()?.clone();
        Some(
            plain_button("undo-rating", format!("Undo {}", last.tag), TEXT_SOFT, cx)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.state.update(cx, |state, cx| {
                        state.undo_last_rating();
                        cx.notify();
                    })
                }))
                .into_any_element(),
        )
    }

    fn render_add_tag(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.adding_tag {
            return outlined_button("open-add-tag", "Add tag", cx)
                .on_click(cx.listener(|this, _, window, cx| this.start_adding_tag(window, cx)))
                .into_any_element();
        }
        h_flex()
            .flex_none()
            .gap(px(10.))
            .child(
                div()
                    .w(px(150.))
                    .child(Input::new(&self.new_tag).aria_label("Tag name").h(px(44.))),
            )
            .child(
                filled_button("add-tag", "Add", TEXT, BACKGROUND, cx)
                    .on_click(cx.listener(|this, _, window, cx| this.add_typed_tag(window, cx))),
            )
            .into_any_element()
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
        let (id, state) = (row.id, self.state.clone());
        let on_pick: Pick = Rc::new(move |fraction, _, cx| {
            state.update(cx, |state, cx| {
                state.play(id, fraction);
                cx.notify();
            })
        });
        let shape = IntensityShape {
            intensity: row.intensity,
            played: self.state.read(cx).player().playhead(id),
            progress: Progress::Dimmed,
            height: 44.0,
            on_pick,
        };
        div()
            .flex_1()
            .min_w(px(160.))
            .h(px(44.))
            .child(shape.render("player-shape"))
            .into_any_element()
    }

    fn render_key_and_tempo(&self, row: &TrackRow, cx: &App) -> AnyElement {
        let key = self.state.read(cx).key_words(row.id, &row.key);
        let tempo = row.tempo();
        let words: Vec<String> = [key, tempo.clone()]
            .into_iter()
            .zip(["", " BPM"])
            .filter(|(value, _)| !value.is_empty())
            .map(|(value, unit)| format!("{value}{unit}"))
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
            .child(self.render_shape(&row, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(10.))
                    .children(self.render_tags(&row, cx))
                    .children(self.render_question(&row, cx))
                    .children(self.render_undo(cx))
                    .child(self.render_add_tag(cx)),
            )
            .into_any_element()
    }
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

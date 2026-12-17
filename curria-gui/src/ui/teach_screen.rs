use std::rc::Rc;

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::Button;
use gpui_kit::{
    AnyElement, App, Context, Entity, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Styled as _, Subscription, Window, div,
    px, rgb,
};

use crate::look::{
    self, ACCENT, BACKGROUND, KEY_ON_ACCENT, KEY_ON_PARTLY, KEY_ON_SELECTED, ON_ACCENT, ON_PARTLY,
    PAGE_MARGIN, PARTLY, RAISED, SELECTED, TEXT, TEXT_MUTED, TEXT_SOFT,
};
use crate::state::{Answer, LibraryState, TeachAction, TeachRun, TrackRow, Verdict};
use crate::ui::controls::{AnswerButton, PlayButton, filled_button, keyed_button};
use crate::ui::shape::{IntensityShape, Pick, Progress};
use crate::ui::teach_aside::{PickSong, teach_aside, verdict_word};

const SHAPE_HEIGHT: f32 = 112.0;

/// Asks whether one song at a time feels like a tag, over the whole window.
pub struct TeachScreen {
    state: Entity<LibraryState>,
    focus: FocusHandle,
    _state_changes: Subscription,
}

impl TeachScreen {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        let state_changes = cx.observe(&state, |_, _, cx| cx.notify());
        Self {
            state,
            focus: cx.focus_handle(),
            _state_changes: state_changes,
        }
    }

    /// Hear the keyboard, unless something on the screen already does.
    pub fn take_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.contains_focused(window, cx) {
            self.focus.focus(window, cx);
        }
    }

    /// Runs before a focused button sees the key, so Space plays rather than
    /// pressing whichever button was clicked last.
    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let held = event.keystroke.modifiers;
        if held.platform || held.control || held.alt {
            return;
        }
        let Some(action) = TeachAction::for_key(&event.keystroke.key) else {
            return;
        };
        cx.stop_propagation();
        if !event.is_held || action.repeats() {
            self.act(action, cx);
        }
    }

    fn act(&self, action: TeachAction, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            state.do_while_teaching(action);
            cx.notify();
        });
    }

    fn acting(&self, button: Button, action: TeachAction, cx: &mut Context<Self>) -> Button {
        button.on_click(cx.listener(move |this, _, _, cx| this.act(action, cx)))
    }

    fn on_pick_song(&self) -> PickSong {
        let state = self.state.clone();
        Rc::new(move |song, cx| {
            state.update(cx, |state, cx| {
                state.teach_song(song);
                cx.notify();
            })
        })
    }

    fn finish_button(&self, button: Button, cx: &mut Context<Self>) -> Button {
        button.on_click(cx.listener(|this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.finish_teaching();
                cx.notify();
            })
        }))
    }

    fn render_header(&self, run: &TeachRun, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let colour = self.state.read(cx).tag_colours().of(run.tag());
        let skip = keyed_button("skip", "Skip", "S", run.current().is_none(), cx);
        let clear = keyed_button(
            "clear",
            "Clear answer",
            "Z",
            run.current_verdict().is_none(),
            cx,
        );
        h_flex()
            .flex_none()
            .gap(px(28.))
            .px(px(PAGE_MARGIN))
            .py(px(18.))
            .child(
                h_flex()
                    .min_w_0()
                    .text_size(px(look::size::TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(div().flex_none().mr(px(5.)).child("Does it feel"))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(rgb(colour))
                            .child(run.tag().to_string()),
                    )
                    .child("?"),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(20.))
                    .child(total(run.count(Answer::Yes), "yes"))
                    .child(total(run.count(Answer::Partly), "partly"))
                    .child(total(run.count(Answer::No), "no")),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(12.))
                    .child(self.acting(skip, TeachAction::Skip, cx))
                    .child(self.acting(clear, TeachAction::ClearAnswer, cx))
                    .child(
                        self.finish_button(filled_button("finish", "Finish", RAISED, TEXT, cx), cx),
                    ),
            )
    }

    fn render_player(&self, row: &TrackRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let player = self.state.read(cx).player();
        let loaded = player.loaded().filter(|loaded| loaded.track == row.id);
        let playing = loaded.is_some_and(|loaded| loaded.playing);
        let elapsed = clock(loaded.map_or(0.0, |loaded| loaded.position_secs));
        let play = PlayButton {
            playing,
            diameter: 72.0,
            icon: 26.0,
            fill: TEXT,
            ink: BACKGROUND,
        }
        .render("teach-play", &row.title, cx);
        h_flex()
            .flex_none()
            .gap(px(20.))
            .mt(px(28.))
            .mb(px(24.))
            .child(self.acting(play, TeachAction::PlayOrPause, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(self.render_shape(row, cx))
                    .child(
                        h_flex()
                            .justify_between()
                            .text_size(px(look::size::SMALL))
                            .text_color(rgb(TEXT_MUTED))
                            .child(elapsed)
                            .child("Space plays. ← → jump 10 seconds. ↑ ↓ change song.")
                            .child(row.duration_secs.map(clock).unwrap_or_default()),
                    ),
            )
    }

    fn render_shape(&self, row: &TrackRow, cx: &App) -> impl IntoElement + use<> {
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
            height: SHAPE_HEIGHT,
            on_pick,
        };
        div()
            .w_full()
            .h(px(SHAPE_HEIGHT))
            .child(shape.render("teach-shape"))
    }

    fn render_answers(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let yes = AnswerButton {
            word: "Yes",
            key: "1",
            fill: ACCENT,
            ink: ON_ACCENT,
            key_ink: KEY_ON_ACCENT,
        };
        let partly = AnswerButton {
            word: "Partly",
            key: "2",
            fill: PARTLY,
            ink: ON_PARTLY,
            key_ink: KEY_ON_PARTLY,
        };
        let no = AnswerButton {
            word: "No",
            key: "3",
            fill: SELECTED,
            ink: TEXT,
            key_ink: KEY_ON_SELECTED,
        };
        let buttons: Vec<_> = [
            (yes, Answer::Yes),
            (partly, Answer::Partly),
            (no, Answer::No),
        ]
        .into_iter()
        .map(|(button, answer)| self.acting(button.render(cx), TeachAction::Answer(answer), cx))
        .collect();
        h_flex().flex_none().gap(px(12.)).children(buttons)
    }

    fn render_question(&self, run: &TeachRun, cx: &mut Context<Self>) -> Option<AnyElement> {
        let song = run.current()?;
        let row = TrackRow::of(song);
        let score = song.scores.get(run.tag()).map(|score| score.score);
        let about = v_flex()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .justify_center()
            .gap(px(14.))
            .child(headline(row.title.clone(), look::title_size(&row.title)))
            .child(
                div()
                    .text_size(px(look::size::ARTIST))
                    .text_color(rgb(TEXT_SOFT))
                    .child(row.artist.clone()),
            )
            .child(
                div()
                    .text_color(rgb(TEXT_MUTED))
                    .child(match run.current_verdict() {
                        Some(verdict) => what_was_said(verdict),
                        None => what_is_known(&row, run.tag(), score),
                    }),
            );
        let question = v_flex()
            .size_full()
            .child(about)
            .child(self.render_player(&row, cx))
            .child(self.render_answers(cx));
        Some(question.into_any_element())
    }

    fn render_end(&self, run: &TeachRun, cx: &mut Context<Self>) -> AnyElement {
        let (title, words) = if run.is_empty() {
            (
                "Nothing to ask",
                format!(
                    "You have answered for every song curria can compare with {}.",
                    run.tag()
                ),
            )
        } else {
            let (yes, partly, no) = (
                run.count(Answer::Yes),
                run.count(Answer::Partly),
                run.count(Answer::No),
            );
            let learning = if yes + partly + no > 0 {
                " Curria is learning from them now."
            } else {
                ""
            };
            (
                "That's all of them",
                format!("{yes} yes, {partly} partly, {no} no.{learning}"),
            )
        };
        let back = filled_button("back", "Back", ACCENT, ON_ACCENT, cx)
            .h(px(56.))
            .px(px(28.))
            .rounded(px(14.));
        v_flex()
            .size_full()
            .justify_center()
            .items_start()
            .gap(px(20.))
            .child(headline(title.into(), look::size::HEADLINE))
            .child(
                div()
                    .text_size(px(look::size::ARTIST))
                    .text_color(rgb(TEXT_SOFT))
                    .child(words),
            )
            .child(self.finish_button(back, cx))
            .into_any_element()
    }

    fn render_main(&self, run: &TeachRun, cx: &mut Context<Self>) -> AnyElement {
        if run.is_loading() {
            return div()
                .text_color(rgb(TEXT_MUTED))
                .child("Choosing songs…")
                .into_any_element();
        }
        self.render_question(run, cx)
            .unwrap_or_else(|| self.render_end(run, cx))
    }
}

fn headline(words: String, size: f32) -> impl IntoElement {
    div()
        .font_family(look::font::DISPLAY)
        .font_weight(FontWeight::BOLD)
        .text_size(px(size))
        .line_height(px(size))
        .child(words)
}

fn total(count: usize, word: &'static str) -> impl IntoElement {
    h_flex()
        .gap(px(5.))
        .text_color(rgb(TEXT_MUTED))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(TEXT))
                .child(count.to_string()),
        )
        .child(word)
}

fn what_was_said(verdict: Verdict) -> String {
    match verdict {
        Verdict::Answered(_) => {
            format!(
                "You answered {}. Answer again to change it.",
                verdict_word(verdict).0
            )
        }
        Verdict::Skipped | Verdict::Unplayable => {
            "You passed over this one. You can still answer.".into()
        }
    }
}

fn what_is_known(row: &TrackRow, tag: &str, score: Option<f64>) -> String {
    let tags: Vec<_> = row.tags.iter().map(|tag| tag.words()).collect();
    let tagged = match tags.as_slice() {
        [] => "It has no tags yet.".to_string(),
        [only] => format!("You tagged it {only}, and that stays."),
        several => format!("You tagged it {}, and those stay.", several.join(", ")),
    };
    match score {
        Some(score) => format!("{tagged} Curria hears {:.0}% {tag} in it.", score * 100.0),
        None => tagged,
    }
}

fn clock(secs: f64) -> String {
    let whole = secs as u64;
    format!("{}:{:02}", whole / 60, whole % 60)
}

impl Render for TeachScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.clone();
        let screen = v_flex()
            .size_full()
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key));
        let Some(run) = state.read(cx).teaching().cloned() else {
            return screen;
        };
        screen.child(self.render_header(&run, cx)).child(
            h_flex()
                .flex_1()
                .min_h_0()
                .items_stretch()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .px(px(PAGE_MARGIN))
                        .pt(px(28.))
                        .pb(px(PAGE_MARGIN))
                        .child(self.render_main(&run, cx)),
                )
                .child(teach_aside(&run, &self.on_pick_song())),
        )
    }
}

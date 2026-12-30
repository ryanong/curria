//! A range of BPMs to type, or the songs close to the selected one, or those
//! with no steady tempo.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, Subscription, TestSupportExt as _, Window, div, px,
    rgb,
};

use super::change_filters;
use super::choice::choice;
use crate::look::{self, TEXT_MUTED};
use crate::state::{BpmChoice, BpmRange, LibraryState, close_words};

const WIDTH: f32 = 320.0;
const MOST_DIGITS: usize = 3;

pub struct BpmMenu {
    state: Entity<LibraryState>,
    from: Entity<InputState>,
    to: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl BpmMenu {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (from, to) = (bpm_input(window, cx), bpm_input(window, cx));
        let subscriptions = vec![
            cx.subscribe(&from, Self::on_input),
            cx.subscribe(&to, Self::on_input),
            cx.observe_in(&state, window, |this, _, window, cx| {
                this.follow_filter(window, cx)
            }),
        ];
        Self {
            state,
            from,
            to,
            _subscriptions: subscriptions,
        }
    }

    fn on_input(&mut self, _: Entity<InputState>, event: &InputEvent, cx: &mut Context<Self>) {
        if let InputEvent::Change = event {
            let typed = self.typed(cx);
            self.choose(BpmChoice::Within(typed), cx);
        }
    }

    fn typed(&self, cx: &App) -> BpmRange {
        let end = |input: &Entity<InputState>| input.read(cx).value().parse().ok();
        BpmRange::new(end(&self.from), end(&self.to))
    }

    /// Show the range in force when it was changed elsewhere, as by Clear.
    /// Ends typed the wrong way round stay as they were typed.
    fn follow_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let in_force = match self.state.read(cx).filters().bpm.choice() {
            BpmChoice::Within(range) => range,
            BpmChoice::Any | BpmChoice::Close | BpmChoice::NoSteadyTempo => BpmRange::default(),
        };
        if in_force != self.typed(cx) {
            for (input, end) in [(&self.from, in_force.from()), (&self.to, in_force.to())] {
                let words = end.map(|bpm| bpm.to_string()).unwrap_or_default();
                input.update(cx, |input, cx| input.set_value(words, window, cx));
            }
        }
        cx.notify();
    }

    fn choose(&self, choice: BpmChoice, cx: &mut App) {
        change_filters(&self.state, cx, |filters| filters.bpm.choose(choice));
    }

    fn choice_button(
        &self,
        id: &'static str,
        words: String,
        bpm: BpmChoice,
        cx: &mut Context<Self>,
    ) -> Button {
        let chosen = self.state.read(cx).filters().bpm.choice() == bpm;
        choice(id, words, chosen, cx)
            .flex_1()
            .on_click(cx.listener(move |this, _, _, cx| this.choose(bpm, cx)))
    }

    /// `Close to Ke Ahi · 90–102`, where there is a song to be close to.
    fn close_choice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.state.read(cx);
        let songs = state.songs_to_fit();
        let title = songs.first()?.track.display_title();
        let title = match songs.len() {
            1 => title.to_string(),
            _ => "both songs".into(),
        };
        let ranges = state.fitted_to().close_tempos();
        let words = match &ranges {
            Some(ranges) => format!("Close to {title} · {}", close_words(ranges)),
            None => format!("Close to {title}"),
        };
        let button = self
            .choice_button("bpm-close", words, BpmChoice::Close, cx)
            .disabled(ranges.is_none())
            .overflow_hidden();
        Some(h_flex().child(button).into_any_element())
    }

    fn half_and_double(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let counts = self.state.read(cx).filters().bpm.counts_half_and_double();
        Checkbox::new("bpm-half-and-double")
            .label("Count half and double time")
            .checked(counts)
            .on_click(cx.listener(|this, count: &bool, _, cx| {
                let count = *count;
                change_filters(&this.state, cx, |filters| {
                    filters.bpm.count_half_and_double(count)
                });
            }))
    }
}

fn bpm_input(window: &mut Window, cx: &mut Context<BpmMenu>) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx).validate(|typed, _| {
            typed.len() <= MOST_DIGITS && typed.chars().all(|typed| typed.is_ascii_digit())
        })
    })
}

fn labelled_input(
    id: &'static str,
    words: &'static str,
    label: &'static str,
    input: &Entity<InputState>,
) -> impl IntoElement {
    h_flex()
        .flex_1()
        .gap(px(8.))
        .child(div().flex_none().text_color(rgb(TEXT_MUTED)).child(words))
        .child(
            div()
                .id(id)
                .flex_1()
                .min_w_0()
                .child(Input::new(input).aria_label(label))
                .test_support(),
        )
}

impl Render for BpmMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let any = self.choice_button("bpm-any", "Any BPM".into(), BpmChoice::Any, cx);
        let none = self.choice_button(
            "bpm-none",
            "No steady tempo".into(),
            BpmChoice::NoSteadyTempo,
            cx,
        );
        v_flex()
            .w(px(WIDTH))
            .gap(px(10.))
            .text_size(px(look::size::SMALL))
            .child(h_flex().gap(px(6.)).child(any).child(none))
            .children(self.close_choice(cx))
            .child(
                h_flex()
                    .gap(px(12.))
                    .child(labelled_input("bpm-from", "From", "Lowest BPM", &self.from))
                    .child(labelled_input("bpm-to", "To", "Highest BPM", &self.to)),
            )
            .child(self.half_and_double(cx))
    }
}

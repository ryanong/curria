//! The page for a new sound tag: describe a sound, or start from a suggestion.
//! The import review's last step shows it too, with the sound tags made there.

use curria::SuggestedSound;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::Disableable as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Div, Entity, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, SharedString, StatefulInteractiveElement as _,
    Styled, Subscription, TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{
    self, ACCENT, BORDER, ON_ACCENT, PAGE_MARGIN, PROBLEM, RAISED, SELECTED, SURFACE, TEXT_MUTED,
};
use crate::state::{Area, LibraryState, songs};
use crate::ui::controls::filled_button;
use crate::ui::words::headline;

const WIDEST: f32 = 720.0;
const BOX_HEIGHT: f32 = 52.0;

pub struct SoundsScreen {
    state: Entity<LibraryState>,
    description: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl SoundsScreen {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let description =
            cx.new(|cx| InputState::new(window, cx).placeholder("singing bowls, acoustic guitar…"));
        let subscriptions = vec![
            cx.observe_in(&state, window, Self::on_state_change),
            cx.subscribe_in(&description, window, Self::on_description),
        ];
        Self {
            state,
            description,
            _subscriptions: subscriptions,
        }
    }

    /// Once its songs are shown a description is done with, so the next one
    /// starts from an empty box.
    fn on_state_change(
        &mut self,
        state: Entity<LibraryState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_done = state.read(cx).sound_line().is_some();
        if is_done && !self.description.read(cx).value().is_empty() {
            self.description
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        cx.notify();
    }

    fn on_description(
        &mut self,
        _: &Entity<InputState>,
        event: &InputEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            InputEvent::Change => self.change(cx, LibraryState::sound_retyped),
            InputEvent::PressEnter { .. } => self.find_described(cx),
            _ => {}
        }
    }

    fn find_described(&self, cx: &mut Context<Self>) {
        let description = self.description.read(cx).value().to_string();
        self.change(cx, |state| state.find_sound(&description));
    }

    fn change(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut LibraryState)) {
        self.state.update(cx, |state, cx| {
            change(state);
            cx.notify();
        });
    }

    fn render_box(&self, cx: &mut Context<Self>) -> Div {
        let is_finding = self.state.read(cx).is_finding_sound();
        let words = if is_finding {
            "Finding songs…"
        } else {
            "Find songs"
        };
        h_flex()
            .gap(px(10.))
            .child(
                Styled::h(Input::new(&self.description), px(BOX_HEIGHT))
                    .aria_label("Describe a sound")
                    .flex_1()
                    .min_w_0()
                    .px(px(16.))
                    .rounded(px(12.))
                    .border_color(rgb(BORDER))
                    .bg(rgb(SURFACE))
                    .text_size(px(look::size::TITLE)),
            )
            .child(
                filled_button("find-sound", words, ACCENT, ON_ACCENT, cx)
                    .flex_none()
                    .h(px(BOX_HEIGHT))
                    .px(px(20.))
                    .disabled(is_finding)
                    .on_click(cx.listener(|this, _, _, cx| this.find_described(cx))),
            )
    }

    /// The sounds to start from, or why there are none.
    fn render_suggestions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let state = self.state.read(cx);
        if let Some(reason) = state.why_no_sounds() {
            return Some(quiet(reason).into_any_element());
        }
        let sounds = &state.suggested_sounds()?.sounds;
        if sounds.is_empty() {
            return None;
        }
        let cards: Vec<_> = sounds.iter().map(|sound| self.card(sound, cx)).collect();
        Some(
            v_flex()
                .mt(px(22.))
                .gap(px(14.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Or start with one of these"),
                )
                .child(div().grid().grid_cols(2).gap(px(10.)).children(cards))
                .into_any_element(),
        )
    }

    fn card(&self, sound: &SuggestedSound, cx: &App) -> AnyElement {
        let tracks = self.state.read(cx).tracks();
        let closest: Vec<_> = sound
            .closest
            .iter()
            .filter_map(|&song| tracks.find(song))
            .map(|song| song.track.display_title())
            .collect();
        let (state, phrase) = (self.state.clone(), sound.text.clone());
        v_flex()
            .id(SharedString::from(format!("suggested-{phrase}")))
            .role(Role::Button)
            .aria_label(phrase.clone())
            .min_w_0()
            .px(px(16.))
            .py(px(12.))
            .rounded(px(12.))
            .bg(rgb(RAISED))
            .hover(|card| card.bg(rgb(SELECTED)))
            .cursor_pointer()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(phrase.clone()),
            )
            .child(quiet(format!("Closest: {}", closest.join(", "))).truncate())
            .on_click(move |_, _, cx| {
                state.update(cx, |state, cx| {
                    state.find_sound(&phrase);
                    cx.notify();
                })
            })
            .test_support()
            .into_any_element()
    }

    /// The sound tags made during the import so far.
    fn render_made(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let made: Vec<_> = self
            .state
            .read(cx)
            .sound_tags_made_in_import()
            .into_iter()
            .map(|tag| {
                div()
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(px(17.))
                    .bg(rgb(SELECTED))
                    .child(format!("{} · {}", tag.term, songs(tag.songs)))
            })
            .collect();
        (!made.is_empty()).then(|| {
            h_flex()
                .flex_wrap()
                .gap(px(8.))
                .child(quiet("Made so far:"))
                .children(made)
        })
    }
}

fn quiet(words: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(look::size::SMALL))
        .text_color(rgb(TEXT_MUTED))
        .child(words.into())
}

fn introduction() -> impl IntoElement {
    v_flex()
        .gap(px(14.))
        .child(headline(
            "Tag songs by how they sound".into(),
            look::size::TAG,
        ))
        .child(div().text_color(rgb(TEXT_MUTED)).child(
            "Describe an instrument, a voice, a beat or a texture. You’ll hear which songs fit \
             before anything is tagged.",
        ))
}

impl Render for SoundsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let is_importing = state.navigation().is_open(&Area::ImportReview);
        let problem = state.sound_problem().map(str::to_string);
        let made = is_importing.then(|| self.render_made(cx)).flatten();
        let page = v_flex()
            .w_full()
            .max_w(px(WIDEST))
            .gap(px(14.))
            .when(!is_importing, |page| page.child(introduction()))
            .children(made)
            .child(self.render_box(cx))
            .children(problem.map(|problem| {
                div()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(PROBLEM))
                    .child(problem)
            }))
            .children(self.render_suggestions(cx));
        if is_importing {
            // The step has its own margins and scrolls as a whole.
            return page.into_any_element();
        }
        v_flex()
            .id("new-sound")
            .size_full()
            .items_center()
            .overflow_y_scroll()
            .px(px(PAGE_MARGIN))
            .pt(px(72.))
            .pb(px(PAGE_MARGIN))
            .child(page)
            .into_any_element()
    }
}

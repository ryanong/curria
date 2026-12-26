//! With a set song selected: the library narrowed to songs that could come
//! after it (similar, more intense or calmer) or between it and the next.

use curria::ListedTrack;
use curria::sets::Direction;
use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, prelude::FluentBuilder as _, px, rgb,
};

use crate::look::{BACKGROUND, RAISED, TEXT, TEXT_MUTED, TEXT_SOFT};
use crate::state::LibraryState;
use crate::ui::controls::filled_button;

pub struct CompareBar {
    state: Entity<LibraryState>,
}

impl CompareBar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }

    fn choice(&self, direction: Option<Direction>, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.state.read(cx).set_panel().direction() == direction;
        let (fill, ink) = if chosen {
            (TEXT, BACKGROUND)
        } else {
            (RAISED, TEXT_SOFT)
        };
        let name = direction.map_or("Any", Direction::name);
        filled_button(
            SharedString::from(format!("compare-{name}")),
            name,
            fill,
            ink,
            cx,
        )
        .rounded(px(9.))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.choose_direction(direction);
                cx.notify();
            })
        }))
        .into_any_element()
    }
}

impl CompareBar {
    fn mode(&self, between: bool, cx: &mut Context<Self>) -> AnyElement {
        let chosen = self.state.read(cx).set_panel().is_between() == between;
        let (fill, ink) = if chosen {
            (TEXT, BACKGROUND)
        } else {
            (RAISED, TEXT_SOFT)
        };
        let words = if between {
            "Between this and next"
        } else {
            "After this song"
        };
        filled_button(
            SharedString::from(format!("compare-mode-{between}")),
            words,
            fill,
            ink,
            cx,
        )
        .rounded(px(9.))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.state.update(cx, |state, cx| {
                state.choose_between(between);
                cx.notify();
            })
        }))
        .into_any_element()
    }
}

/// `Kora Dawn · 8A · 122 BPM`.
fn song_line(song: &ListedTrack) -> String {
    let key = song.camelot.clone();
    let bpm = song.tempo.map(|tempo| format!("{} BPM", tempo.words()));
    std::iter::once(song.track.display_title().to_string())
        .chain(key)
        .chain(bpm)
        .collect::<Vec<_>>()
        .join(" · ")
}

impl Render for CompareBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let in_set = matches!(state.navigation().current(), crate::state::Area::Set(_));
        let Some(from) = state.compared_song().map(song_line) else {
            return match in_set {
                true => v_flex()
                    .gap(px(6.))
                    .child(heading())
                    .child(
                        div()
                            .text_color(rgb(TEXT_MUTED))
                            .child("Choose a song in the set to see what could follow it."),
                    )
                    .into_any_element(),
                false => div().into_any_element(),
            };
        };
        let between = state.set_panel().is_between();
        let next = state.song_after_compared().map(song_line);
        let has_next = next.is_some();
        let fitting_to: Vec<String> = std::iter::once(from)
            .chain(next.filter(|_| between))
            .collect();
        let modes: Vec<_> = std::iter::once(false)
            .chain(has_next.then_some(true))
            .map(|between| self.mode(between, cx))
            .collect();
        let choices: Vec<_> = std::iter::once(None)
            .chain(Direction::ALL.into_iter().map(Some))
            .map(|direction| self.choice(direction, cx))
            .collect();
        v_flex()
            .when(!in_set, |bar| bar.mt(px(14.)))
            .gap(px(6.))
            .child(heading())
            .child(h_flex().flex_wrap().gap(px(6.)).children(modes))
            .children(
                fitting_to
                    .into_iter()
                    .map(|line| div().truncate().text_color(rgb(TEXT_MUTED)).child(line)),
            )
            .when(!between, |bar| {
                bar.child(h_flex().flex_wrap().gap(px(6.)).children(choices))
            })
            .into_any_element()
    }
}

fn heading() -> impl IntoElement {
    div()
        .text_size(px(crate::look::size::SECTION))
        .font_weight(FontWeight::BOLD)
        .child("What comes next?")
}

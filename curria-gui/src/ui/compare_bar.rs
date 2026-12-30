//! Beside a set, on one line: a menu to choose between songs that could go
//! before or after its selected song, songs to go between it and the next, and
//! the whole library; the song itself; and a menu to narrow by intensity.

use curria::sets::IntensityLevel;
use gpui_kit::base::h_flex;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::{
    Anchor, App, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px, rgb,
};

use crate::look::{self, RAISED, TEXT, TEXT_SOFT};
use crate::state::{LibraryState, WhatNext};
use crate::ui::controls::filled_button;

const HEIGHT: f32 = 32.0;

pub struct CompareBar {
    state: Entity<LibraryState>,
}

impl CompareBar {
    pub fn new(state: Entity<LibraryState>, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self { state }
    }

    fn what_next_menu(&self, cx: &App) -> impl IntoElement + use<> {
        let chosen = self.state.read(cx).what_next().short_name();
        let state = self.state.clone();
        menu_button("what-next", chosen, cx)
            .accessibility_label(format!("What to list: {chosen}"))
            .dropdown_menu(move |menu, _, cx| {
                WhatNext::ALL.into_iter().fold(menu, |menu, choice| {
                    menu.item(what_next_item(choice, &state, cx))
                })
            })
    }

    fn intensity_menu(&self, cx: &App) -> impl IntoElement + use<> {
        let level = self.state.read(cx).set_panel().intensity_level();
        let state = self.state.clone();
        menu_button("intensity", short_level_name(level), cx)
            .accessibility_label(format!("Intensity: {}", level_name(level)))
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, _, cx| {
                std::iter::once(None)
                    .chain(IntensityLevel::all().map(Some))
                    .fold(menu, |menu, level| menu.item(level_item(level, &state, cx)))
            })
    }
}

fn what_next_item(choice: WhatNext, state: &Entity<LibraryState>, cx: &App) -> PopupMenuItem {
    let now = state.read(cx);
    let state = state.clone();
    PopupMenuItem::new(choice.name())
        .checked(now.what_next() == choice)
        .disabled(!now.can_choose(choice))
        .on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.choose_what_next(choice);
                cx.notify();
            })
        })
}

fn level_item(
    level: Option<IntensityLevel>,
    state: &Entity<LibraryState>,
    cx: &App,
) -> PopupMenuItem {
    let now = state.read(cx);
    let chosen = now.set_panel().intensity_level() == level;
    let words = level_line(level, now.compared_level());
    let state = state.clone();
    PopupMenuItem::new(words)
        .checked(chosen)
        .on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.choose_intensity_level(level);
                cx.notify();
            })
        })
}

/// A level's line in the menu, marked when the selected song is at it.
fn level_line(level: Option<IntensityLevel>, of_song: Option<IntensityLevel>) -> String {
    let name = level_name(level);
    if level.is_some() && level == of_song {
        format!("{name} · This song")
    } else {
        name
    }
}

/// `1 · Calmest`, or only the number between the ends.
fn level_name(level: Option<IntensityLevel>) -> String {
    let number = short_level_name(level);
    match level {
        Some(IntensityLevel::LOWEST) => format!("{number} · Calmest"),
        Some(IntensityLevel::HIGHEST) => format!("{number} · Most intense"),
        _ => number,
    }
}

/// Short enough to leave the song's name some room in the smallest window.
fn short_level_name(level: Option<IntensityLevel>) -> String {
    level.map_or("Any".into(), |level| level.number().to_string())
}

fn menu_button(id: &'static str, words: impl Into<SharedString>, cx: &App) -> Button {
    filled_button(id, words, RAISED, TEXT, cx)
        .dropdown_caret(true)
        .flex_none()
        .h(px(HEIGHT))
        .px(px(10.))
        .rounded(px(9.))
        .text_size(px(look::size::SMALL))
}

/// `Ke Ahi`, or `Ke Ahi → Odo` between two songs.
fn fitting_to(state: &LibraryState) -> SharedString {
    if state.what_next() == WhatNext::WholeLibrary {
        return SharedString::default();
    }
    let Some(from) = state.compared_song() else {
        return "Choose a song in the set".into();
    };
    let from = from.track.display_title();
    let next = state
        .song_after_selected()
        .filter(|_| state.what_next() == WhatNext::Between);
    match next {
        Some(next) => format!("{from} → {}", next.track.display_title()).into(),
        None => from.to_string().into(),
    }
}

impl Render for CompareBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = self.state.read(cx);
        let narrows = state.what_next() != WhatNext::Between && state.compared_song().is_some();
        h_flex()
            .h(px(HEIGHT))
            .gap(px(8.))
            .child(self.what_next_menu(cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(look::size::SMALL))
                    .text_color(rgb(TEXT_SOFT))
                    .child(fitting_to(state)),
            )
            .children(narrows.then(|| self.intensity_menu(cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_selected_songs_level_is_marked() {
        let six = IntensityLevel::new(6);

        assert_eq!(level_line(six, six), "6 · This song");
        assert_eq!(level_line(IntensityLevel::new(7), six), "7");
    }

    #[test]
    fn no_line_is_marked_for_a_song_not_measured() {
        assert_eq!(level_line(None, None), "Any");
    }
}

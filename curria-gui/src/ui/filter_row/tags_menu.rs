//! Personal tags and sound tags to choose several of.

use gpui_kit::base::{h_flex, v_flex};
use gpui_kit::component::button::Button;
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::change_filters;
use super::choice::{choice, dotted_choice, heading};
use crate::state::{LibraryState, TagFilter, TagMatch};

const WIDTH: f32 = 340.0;
/// Taller lists scroll, to stay inside the smallest window.
const TALLEST: f32 = 320.0;
const GAP: f32 = 6.0;

pub fn tags_menu(state: &Entity<LibraryState>, cx: &App) -> AnyElement {
    div()
        .id("tags-to-choose")
        .w(px(WIDTH))
        .max_h(px(TALLEST))
        .overflow_y_scroll()
        .child(tag_choices(state, cx))
        .into_any_element()
}

pub fn tag_choices(state: &Entity<LibraryState>, cx: &App) -> AnyElement {
    let now = state.read(cx);
    let personal = now.tag_colours().names().iter();
    let personal: Vec<_> = personal
        .map(|tag| personal_choice(tag, state, cx))
        .chain([no_personal_tag(state, cx)])
        .collect();
    let sounds: Vec<_> = now
        .saved_sound_tags()
        .iter()
        .map(|term| sound_choice(term, state, cx))
        .collect();
    let matching = TagMatch::BOTH.map(|matching| match_choice(matching, state, cx));
    v_flex()
        .gap(px(10.))
        .child(h_flex().gap(px(GAP)).children(matching))
        .child(heading("PERSONAL TAGS"))
        .child(h_flex().flex_wrap().gap(px(GAP)).children(personal))
        .children((!sounds.is_empty()).then(|| heading("SOUND TAGS")))
        .child(h_flex().flex_wrap().gap(px(GAP)).children(sounds))
        .into_any_element()
}

fn match_choice(matching: TagMatch, state: &Entity<LibraryState>, cx: &App) -> Button {
    let chosen = state.read(cx).filters().tags.matching() == matching;
    let button = choice(matching.name(), matching.name(), chosen, cx).flex_1();
    changes_tags(button, state, move |tags| tags.match_by(matching))
}

fn personal_choice(tag: &str, state: &Entity<LibraryState>, cx: &App) -> Button {
    let now = state.read(cx);
    let chosen = now.filters().tags.has_personal(tag);
    let colour = now.tag_colours().of(tag);
    let button = dotted_choice(format!("personal-tag-{tag}"), tag, colour, chosen, cx);
    let tag = tag.to_string();
    changes_tags(button, state, move |tags| tags.choose_personal(&tag))
}

fn no_personal_tag(state: &Entity<LibraryState>, cx: &App) -> Button {
    let chosen = state.read(cx).filters().tags.wants_no_personal_tag();
    let button = choice("no-personal-tag", "No personal tag", chosen, cx);
    changes_tags(button, state, TagFilter::choose_no_personal_tag)
}

fn sound_choice(term: &str, state: &Entity<LibraryState>, cx: &App) -> Button {
    let chosen = state.read(cx).filters().tags.has_sound(term);
    let button = choice(format!("sound-tag-{term}"), term.to_string(), chosen, cx);
    let term = term.to_string();
    changes_tags(button, state, move |tags| tags.choose_sound(&term))
}

fn changes_tags(
    button: Button,
    state: &Entity<LibraryState>,
    change: impl Fn(&mut TagFilter) + 'static,
) -> Button {
    let state = state.clone();
    button.on_click(move |_, _, cx| {
        change_filters(&state, cx, |filters| change(&mut filters.tags));
    })
}

//! The row of filters under the search box, the same in the Library and
//! beside a set. Those there is no room for are under More.

mod bpm_menu;
mod choice;
mod key_menu;
mod more_menu;
mod one_of;
mod tags_menu;

use curria::sets::IntensityLevel;
use gpui_kit::base::h_flex;
use gpui_kit::component::Sizable as _;
use gpui_kit::component::button::Button;
use gpui_kit::component::popover::Popover;
use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _,
    Render, Styled as _, Window, px,
};

use crate::look::{self, BACKGROUND, RAISED, TEXT, TEXT_SOFT};
use crate::state::{FilterKind, LibraryState, SongFilters};
use crate::ui::controls::{filled_button, plain_button};
use bpm_menu::BpmMenu;

const HEIGHT: f32 = 32.0;
const TEXT_SIZE: f32 = 13.0;

/// The narrowest row with room for all six filters and Clear.
const FITS_ALL: f32 = 600.0;
/// The narrowest row with room for Tags beside the first three and More.
const FITS_TAGS: f32 = 340.0;

pub struct FilterRow {
    state: Entity<LibraryState>,
    bpm_menu: Entity<BpmMenu>,
    width: f32,
}

impl FilterRow {
    pub fn new(state: Entity<LibraryState>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&state, |_, _, cx| cx.notify()).detach();
        Self {
            bpm_menu: cx.new(|cx| BpmMenu::new(state.clone(), window, cx)),
            state,
            width: FITS_ALL,
        }
    }

    pub fn fit_to(&mut self, width: f32, cx: &mut Context<Self>) {
        if width != self.width {
            self.width = width;
            cx.notify();
        }
    }

    fn control(&self, kind: FilterKind, cx: &App) -> AnyElement {
        match kind {
            FilterKind::Key => self.key_control(cx),
            FilterKind::Bpm => self.bpm_control(cx),
            FilterKind::Intensity => one_of::intensity_menu(self.chip(kind, cx), &self.state),
            FilterKind::Length => one_of::length_menu(self.chip(kind, cx), &self.state),
            FilterKind::Tags => self.tags_control(cx),
            FilterKind::NotInASet => choice::not_in_a_set(&self.state, cx)
                .flex_none()
                .h(px(HEIGHT))
                .px(px(7.))
                .text_size(px(TEXT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .into_any_element(),
        }
    }

    fn key_control(&self, cx: &App) -> AnyElement {
        let state = self.state.clone();
        Popover::new("key-menu")
            .trigger(self.chip(FilterKind::Key, cx))
            .content(move |_, _, cx| key_menu::key_menu(&state, cx))
            .into_any_element()
    }

    fn bpm_control(&self, cx: &App) -> AnyElement {
        let menu = self.bpm_menu.clone();
        Popover::new("bpm-menu")
            .trigger(self.chip(FilterKind::Bpm, cx))
            .content(move |_, _, _| menu.clone())
            .into_any_element()
    }

    fn tags_control(&self, cx: &App) -> AnyElement {
        let state = self.state.clone();
        Popover::new("tags-menu")
            .trigger(self.chip(FilterKind::Tags, cx))
            .content(move |_, _, cx| tags_menu::tags_menu(&state, cx))
            .into_any_element()
    }

    fn more_control(&self, under_it: Vec<FilterKind>, cx: &App) -> AnyElement {
        let now = self.state.read(cx);
        let (filters, fitted) = (now.filters(), now.fitted_to());
        let is_on = under_it
            .iter()
            .any(|kind| filters.is_kind_on(*kind, &fitted));
        let state = self.state.clone();
        Popover::new("more-menu")
            .trigger(self.menu_chip("filter-More", "More".into(), is_on, cx))
            .content(move |_, _, cx| more_menu::more_menu(&under_it, &state, cx))
            .into_any_element()
    }

    /// A filter's button: its name, or what is chosen while it is on.
    fn chip(&self, kind: FilterKind, cx: &App) -> Button {
        let now = self.state.read(cx);
        let (filters, fitted) = (now.filters(), now.fitted_to());
        let words = filters.words(kind, &fitted, now.key_notation());
        let is_on = filters.is_kind_on(kind, &fitted);
        let label = match is_on {
            true => format!("{}: {words}", kind.name()),
            false => kind.name().to_string(),
        };
        self.menu_chip(chip_id(kind), words, is_on, cx)
            .accessibility_label(label)
    }

    /// Beside a set there is no room for the arrows of a menu.
    fn menu_chip(&self, id: &'static str, words: String, is_on: bool, cx: &App) -> Button {
        let (fill, ink) = colours(is_on);
        filled_button(id, words, fill, ink, cx)
            .small()
            .dropdown_caret(self.width >= FITS_ALL)
            .flex_none()
            .h(px(HEIGHT))
            .px(px(7.))
            .rounded(px(9.))
            .text_size(px(TEXT_SIZE))
    }
}

fn chip_id(kind: FilterKind) -> &'static str {
    match kind {
        FilterKind::Key => "filter-Key",
        FilterKind::Bpm => "filter-BPM",
        FilterKind::Intensity => "filter-Intensity",
        FilterKind::Length => "filter-Length",
        FilterKind::Tags => "filter-Tags",
        FilterKind::NotInASet => "filter-NotInASet",
    }
}

/// A choice that is on stands out from those that are not.
fn colours(is_on: bool) -> (look::Rgb, look::Rgb) {
    if is_on {
        (TEXT, BACKGROUND)
    } else {
        (RAISED, TEXT_SOFT)
    }
}

/// The filters shown in a row this wide, and those left under More.
fn split_to_fit(width: f32) -> (Vec<FilterKind>, Vec<FilterKind>) {
    FilterKind::ALL.into_iter().partition(|kind| match kind {
        FilterKind::Key | FilterKind::Bpm | FilterKind::Intensity => true,
        FilterKind::Tags => width >= FITS_TAGS,
        FilterKind::Length | FilterKind::NotInASet => width >= FITS_ALL,
    })
}

/// Turns every filter of the place in sight off.
pub fn clear_filters_button(state: &Entity<LibraryState>, cx: &App) -> Button {
    let state = state.clone();
    plain_button("clear-filters", "Clear", TEXT_SOFT, cx)
        .small()
        .accessibility_label("Clear filters")
        .flex_none()
        .h(px(HEIGHT))
        .px(px(8.))
        .text_size(px(TEXT_SIZE))
        .on_click(move |_, _, cx| {
            state.update(cx, |state, cx| {
                state.clear_filters();
                cx.notify();
            })
        })
}

fn change_filters(
    state: &Entity<LibraryState>,
    cx: &mut App,
    change: impl FnOnce(&mut SongFilters),
) {
    state.update(cx, |state, cx| {
        state.change_filters(change);
        cx.notify();
    });
}

impl Render for FilterRow {
    /// Beside a set, Clear is on the line above, as there is no room here.
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (shown, under_more) = split_to_fit(self.width);
        let now = self.state.read(cx);
        let clears = now.has_filters_on() && !now.is_beside_a_set();
        let more = (!under_more.is_empty()).then(|| self.more_control(under_more, cx));
        h_flex()
            .flex_wrap()
            .gap(px(5.))
            .children(shown.into_iter().map(|kind| self.control(kind, cx)))
            .children(more)
            .children(clears.then(|| clear_filters_button(&self.state, cx)))
    }
}

/// `1 · Calmest`, or only the number between the ends.
fn level_name(level: IntensityLevel) -> String {
    let number = level.number();
    match level {
        IntensityLevel::LOWEST => format!("{number} · Calmest"),
        IntensityLevel::HIGHEST => format!("{number} · Most intense"),
        _ => number.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(kinds: &[FilterKind]) -> Vec<&'static str> {
        kinds.iter().map(|kind| kind.name()).collect()
    }

    #[test]
    fn a_wide_row_shows_every_filter() {
        let (shown, under_more) = split_to_fit(FITS_ALL);

        assert_eq!(shown, FilterKind::ALL);
        assert!(under_more.is_empty());
    }

    #[test]
    fn beside_a_set_length_and_sets_are_under_more() {
        let (shown, under_more) = split_to_fit(FITS_TAGS);

        assert_eq!(names(&shown), ["Key", "BPM", "Intensity", "Tags"]);
        assert_eq!(names(&under_more), ["Length", "Not in a set"]);
    }

    #[test]
    fn in_the_narrowest_row_tags_are_under_more_too() {
        let (_, under_more) = split_to_fit(FITS_TAGS - 1.0);

        assert_eq!(names(&under_more), ["Length", "Tags", "Not in a set"]);
    }
}

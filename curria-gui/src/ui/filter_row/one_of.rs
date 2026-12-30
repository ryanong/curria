//! The menus of which one line is chosen: Intensity and Length.

use curria::sets::IntensityLevel;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::{AnyElement, App, Entity, IntoElement};

use super::{change_filters, level_name};
use crate::state::{LengthFilter, LibraryState, SongFilters};

pub fn intensity_menu(chip: Button, state: &Entity<LibraryState>) -> AnyElement {
    let state = state.clone();
    chip.dropdown_menu(move |menu, _, cx| {
        std::iter::once(None)
            .chain(IntensityLevel::all().map(Some))
            .fold(menu, |menu, level| menu.item(level_item(level, &state, cx)))
    })
    .into_any_element()
}

fn level_item(
    level: Option<IntensityLevel>,
    state: &Entity<LibraryState>,
    cx: &App,
) -> PopupMenuItem {
    let now = state.read(cx);
    let chosen = now.filters().intensity == level;
    let words = level_line(level, now.compared_level());
    item(words, chosen, state, move |filters| {
        filters.intensity = level
    })
}

/// A level's line in the menu, marked when the selected song is at it.
fn level_line(level: Option<IntensityLevel>, of_song: Option<IntensityLevel>) -> String {
    match level {
        None => "Any".into(),
        Some(level) if of_song == Some(level) => format!("{} · This song", level_name(level)),
        Some(level) => level_name(level),
    }
}

pub fn length_menu(chip: Button, state: &Entity<LibraryState>) -> AnyElement {
    let state = state.clone();
    chip.dropdown_menu(move |menu, _, cx| {
        let chosen = state.read(cx).filters().length;
        std::iter::once(None)
            .chain(LengthFilter::ALL.map(Some))
            .fold(menu, |menu, length| {
                let is_chosen = chosen == length;
                menu.item(item(
                    length_name(length).into(),
                    is_chosen,
                    &state,
                    move |filters| filters.length = length,
                ))
            })
    })
    .into_any_element()
}

pub fn length_name(length: Option<LengthFilter>) -> &'static str {
    length.map_or("Any length", LengthFilter::name)
}

fn item(
    words: String,
    chosen: bool,
    state: &Entity<LibraryState>,
    choose: impl Fn(&mut SongFilters) + 'static,
) -> PopupMenuItem {
    let state = state.clone();
    PopupMenuItem::new(words)
        .checked(chosen)
        .on_click(move |_, _, cx| change_filters(&state, cx, &choose))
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

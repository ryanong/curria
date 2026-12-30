//! Choosing what is listed beside a set from its menus, in the real main
//! window. GPUI's macOS platform runs only on the main thread, so these don't
//! use the test harness.

mod support;

use curria::sets::IntensityLevel;
use curria_gui::state::{Area, WhatNext};
use support::window::Ui;
use support::{library_of, open};

/// The open set "Friday" has "Ke Ahi", selected, then "Odo".
fn beside_friday(name: &str) -> Ui {
    let path = library_of(name, &["Ke Ahi", "Odo", "Orion"]);
    let friday = open(&path).create_set("Friday", None).unwrap().id;
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_panel().set().is_some());
    let (ke_ahi, odo) = (ui.song("Ke Ahi"), ui.song("Odo"));
    ui.act(|state| state.open_area(Area::Set(friday)));
    ui.act(|state| state.add_or_remove_song(ke_ahi));
    ui.act(|state| state.add_or_remove_song(odo));
    ui.act(|state| state.select_set_song(ke_ahi));
    ui
}

fn the_first_choice_is_before_this_song() {
    let mut ui = beside_friday("menu-before");

    ui.click("what-next");
    ui.press("down");
    ui.press("enter");

    assert_eq!(ui.read(|state| state.what_next()), WhatNext::Before);
}

fn the_last_choice_is_the_whole_library() {
    let mut ui = beside_friday("menu-whole");

    ui.click("what-next");
    ui.press("up");
    ui.press("enter");

    assert_eq!(ui.read(|state| state.what_next()), WhatNext::WholeLibrary);
}

fn the_intensity_menu_starts_with_the_calmest_level() {
    let mut ui = beside_friday("menu-first-level");

    ui.click("intensity");
    ui.press("down");
    ui.press("down");
    ui.press("enter");

    let level = ui.read(|state| state.set_panel().intensity_level());
    assert_eq!(level, Some(IntensityLevel::LOWEST));
    assert_eq!(
        ui.label("intensity").as_deref(),
        Some("Intensity: 1 · Calmest")
    );
}

fn the_intensity_menu_ends_with_the_most_intense_level() {
    let mut ui = beside_friday("menu-last-level");

    ui.click("intensity");
    ui.press("up");
    ui.press("enter");

    let level = ui.read(|state| state.set_panel().intensity_level());
    assert_eq!(level, Some(IntensityLevel::HIGHEST));
}

fn any_stops_narrowing_by_intensity() {
    let mut ui = beside_friday("menu-any");
    ui.act(|state| state.choose_intensity_level(IntensityLevel::new(5)));

    ui.click("intensity");
    ui.click_labelled("Any");

    assert_eq!(ui.read(|state| state.set_panel().intensity_level()), None);
}

fn the_whole_library_is_not_narrowed_by_intensity() {
    let mut ui = beside_friday("menu-whole-direction");

    ui.act(|state| state.choose_what_next(WhatNext::WholeLibrary));

    assert!(ui.bounds("intensity").is_none());
}

fn name_and_feel_are_offered_only_while_searching() {
    let mut ui = beside_friday("scopes-beside-set");
    assert!(ui.bounds("scope-Name").is_none());

    ui.act(|state| state.type_query("orion".into()));

    assert!(ui.bounds("scope-Name").is_some());
}

macro_rules! run {
    ($($case:ident),* $(,)?) => {
        $(
            $case();
            println!("{} ... ok", stringify!($case));
        )*
    };
}

#[cfg(target_os = "macos")]
fn main() {
    run![
        the_first_choice_is_before_this_song,
        the_last_choice_is_the_whole_library,
        the_intensity_menu_starts_with_the_calmest_level,
        the_intensity_menu_ends_with_the_most_intense_level,
        any_stops_narrowing_by_intensity,
        the_whole_library_is_not_narrowed_by_intensity,
        name_and_feel_are_offered_only_while_searching,
    ];
}

#[cfg(not(target_os = "macos"))]
fn main() {}

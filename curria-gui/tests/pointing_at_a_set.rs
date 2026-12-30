//! Pointing at the picture of a set, in the real main window. GPUI's macOS
//! platform runs only on the main thread, so these don't use the test harness.

mod support;

use curria_gui::state::Area;
use gpui_kit::SharedString;
use support::window::Ui;
use support::{library_of, open};

/// The open set "Friday" has "Ke Ahi", then "Odo".
fn friday(name: &str) -> Ui {
    let path = library_of(name, &["Ke Ahi", "Odo"]);
    let friday = open(&path).create_set("Friday", None).unwrap().id;
    let mut ui = Ui::on(path);
    ui.until(|state| state.set_panel().set().is_some());
    let (ke_ahi, odo) = (ui.song("Ke Ahi"), ui.song("Odo"));
    ui.act(|state| state.open_area(Area::Set(friday)));
    ui.act(|state| state.add_or_remove_song(ke_ahi));
    ui.act(|state| state.add_or_remove_song(odo));
    ui
}

fn graph_of(ui: &mut Ui, title: &str) -> SharedString {
    format!("bar-{}", ui.song(title).0).into()
}

fn pointing_at_a_songs_graph_names_the_song() {
    let mut ui = friday("point-names");
    let odo = graph_of(&mut ui, "Odo");

    ui.point_along(odo, 0.5);

    let moment = ui.read(|state| state.pointed_moment()).unwrap();
    assert_eq!(moment.title, "Odo");
}

fn no_song_is_named_once_the_pointer_leaves_the_graph() {
    let mut ui = friday("point-leaves");
    let odo = graph_of(&mut ui, "Odo");
    ui.point_along(odo, 0.5);

    let library = SharedString::from(format!("sidebar-{:?}", Area::Library));
    ui.point_along(library, 0.5);

    assert_eq!(ui.read(|state| state.pointed_moment()), None);
}

#[cfg(target_os = "macos")]
fn main() {
    pointing_at_a_songs_graph_names_the_song();
    no_song_is_named_once_the_pointer_leaves_the_graph();
}

#[cfg(not(target_os = "macos"))]
fn main() {}

//! The gpui views. Everything that depends on the toolkit lives here.

mod appearance;
mod assets;
mod controls;
mod job_bar;
mod library_screen;
mod main_window;
mod nav_bar;
mod player_bar;
mod playlists_panel;
mod shape;
mod song_list;
mod tag_chip;
mod teach_aside;
mod teach_chooser;
mod teach_screen;
mod toolbar;

pub use appearance::dress;
pub use assets::Assets;
pub use main_window::MainWindow;

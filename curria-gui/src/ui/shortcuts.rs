//! The app-wide actions: each one's key and its place on the menu bar, so a
//! key and its menu item cannot drift apart.

use gpui_kit::base::input::{Copy, Cut, Paste, Redo, SelectAll, Undo};
use gpui_kit::{App, KeyBinding, Menu, MenuItem, OsAction, actions};

/// The main window's key context.
pub const MAIN_WINDOW: &str = "MainWindow";
/// The key context of a panel that answers ↑, ↓ and Return itself.
pub const OWN_KEYS: &str = "OwnKeys";

actions!(
    curria,
    [
        Quit,
        Hide,
        HideOthers,
        CloseWindow,
        Minimize,
        ToggleFullScreen,
        PlayOrPause,
        JumpBack,
        JumpForward,
        PreviousSong,
        NextSong,
        OpenLibrary,
        OpenNewSongs,
        OpenPersonalTags,
        OpenSoundTags,
        OpenSources,
        OpenSettings,
        FindSongs,
        FindInSidebar,
        NewSet,
        NewTag,
        UpdateLibrary,
        SelectPrevious,
        SelectNext,
        PlaySelected,
        Cancel,
    ]
);

/// Bare keys never act while the user types, nor on a panel with its own.
const NOT_TYPING: &str = "MainWindow && !Input";
const IN_A_LIST: &str = "MainWindow && !Input && !OwnKeys";
/// A click on a row gives the toolkit's table the focus, and the table binds
/// the arrow keys for itself. Bound here as well, they stay the app's.
const IN_A_TABLE: &str = "MainWindow > DataTable";

/// Bind every key and set the menu bar. Called once at startup.
pub fn install(cx: &mut App) {
    cx.bind_keys(bindings());
    cx.on_action(|_: &Quit, cx| cx.quit());
    cx.on_action(|_: &Hide, cx| cx.hide());
    cx.on_action(|_: &HideOthers, cx| cx.hide_other_apps());
    cx.set_menus(menus());
}

fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("alt-cmd-h", HideOthers, None),
        KeyBinding::new("cmd-w", CloseWindow, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-m", Minimize, Some(MAIN_WINDOW)),
        KeyBinding::new("ctrl-cmd-f", ToggleFullScreen, Some(MAIN_WINDOW)),
        KeyBinding::new("space", PlayOrPause, Some(NOT_TYPING)),
        KeyBinding::new("left", JumpBack, Some(NOT_TYPING)),
        KeyBinding::new("right", JumpForward, Some(NOT_TYPING)),
        KeyBinding::new("cmd-left", PreviousSong, Some(NOT_TYPING)),
        KeyBinding::new("cmd-right", NextSong, Some(NOT_TYPING)),
        KeyBinding::new("cmd-1", OpenLibrary, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-2", OpenNewSongs, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-3", OpenPersonalTags, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-4", OpenSoundTags, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-5", OpenSources, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-,", OpenSettings, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-f", FindSongs, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-k", FindInSidebar, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-n", NewSet, Some(MAIN_WINDOW)),
        KeyBinding::new("shift-cmd-n", NewTag, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-r", UpdateLibrary, Some(MAIN_WINDOW)),
        KeyBinding::new("cmd-c", Copy, Some(NOT_TYPING)),
        KeyBinding::new("cmd-v", Paste, Some(NOT_TYPING)),
        KeyBinding::new("up", SelectPrevious, Some(IN_A_LIST)),
        KeyBinding::new("down", SelectNext, Some(IN_A_LIST)),
        KeyBinding::new("enter", PlaySelected, Some(IN_A_LIST)),
        KeyBinding::new("left", JumpBack, Some(IN_A_TABLE)),
        KeyBinding::new("right", JumpForward, Some(IN_A_TABLE)),
        KeyBinding::new("up", SelectPrevious, Some(IN_A_TABLE)),
        KeyBinding::new("down", SelectNext, Some(IN_A_TABLE)),
        KeyBinding::new("escape", Cancel, Some(MAIN_WINDOW)),
    ]
}

fn menus() -> Vec<Menu> {
    vec![
        Menu::new("Curria").items([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Hide Curria", Hide),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::separator(),
            MenuItem::action("Quit Curria", Quit),
        ]),
        Menu::new("File").items([
            MenuItem::action("New Set", NewSet),
            MenuItem::action("New Tag", NewTag),
            MenuItem::separator(),
            MenuItem::action("Update Library", UpdateLibrary),
            MenuItem::separator(),
            MenuItem::action("Close Window", CloseWindow),
        ]),
        Menu::new("Edit").items([
            MenuItem::os_action("Undo", Undo, OsAction::Undo),
            MenuItem::os_action("Redo", Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
            MenuItem::separator(),
            MenuItem::action("Find", FindSongs),
            MenuItem::action("Find a Set or Tag", FindInSidebar),
        ]),
        Menu::new("View").items([
            MenuItem::action("Library", OpenLibrary),
            MenuItem::action("New Songs", OpenNewSongs),
            MenuItem::action("Personal Tags", OpenPersonalTags),
            MenuItem::action("Sound Tags", OpenSoundTags),
            MenuItem::action("Sources", OpenSources),
            MenuItem::separator(),
            MenuItem::action("Enter Full Screen", ToggleFullScreen),
        ]),
        Menu::new("Playback").items([
            MenuItem::action("Play/Pause", PlayOrPause),
            MenuItem::action("Back 10 Seconds", JumpBack),
            MenuItem::action("Forward 10 Seconds", JumpForward),
            MenuItem::separator(),
            MenuItem::action("Previous Song", PreviousSong),
            MenuItem::action("Next Song", NextSong),
        ]),
        Menu::new("Window").items([MenuItem::action("Minimize", Minimize)]),
    ]
}

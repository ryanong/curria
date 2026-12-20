# Design

## Context

The GUI is GPUI (via `gpui-kit`, pinned). `main.rs` opens one window and quits when it closes; it registers no actions, key bindings or menus. Keys are handled per screen with `on_key_down`: New songs (tag keys, space, arrows), Teach (answers, space), the set panel (delete/backspace) and the new tag songs list. `keyboard/` maps tag keys by physical position for the user's layout.

## Goals / Non-Goals

**Goals:**
- One place that declares every app-wide action, its key and its menu item.
- Screen keys and typing keep priority where the spec says so.

**Non-Goals:**
- User-editable key bindings.
- Settings (⌘,) and back/forward history.

## Decisions

**GPUI actions + `cx.bind_keys` + `cx.set_menus`.** Each shortcut is a GPUI action (`actions!`), bound once at startup and listed on a menu item, so a key and its menu entry can't drift. A manual `on_key_down` on the root view would also work, but it gives no menu integration and no disabled state.

**Key context to protect typing.** Text fields carry a key context (`TextInput`), and the playback and list bindings are scoped to `!TextInput`. ⌘ bindings (navigation, quit, File) have no such scope, so they work while typing. This is simpler than having each handler check focus.

**Handlers live on `MainWindow`, behaviour on `LibraryState`.** `MainWindow` registers `on_action` listeners on its root element and delegates to `LibraryState` methods that already exist or are added (`toggle_playback`, `seek_by`, `next_song`, `open(Area)`, …). The UI stays thin.

**Remove the screen-level space handling.** The New songs and Teach handlers drop `space` (and New songs drops ←/→) because the app-wide actions now cover them. Their other keys stay. `ReviewAction::PlayOrPause` and `TeachAction::PlayOrPause` go away if nothing else uses them.

**Menu enabled state.** Disabled items come from GPUI's action availability: a handler is registered only when its action can run (e.g. no playback handlers while nothing is loaded), so GPUI greys out the item.

**Esc stays per screen.** Each screen with a pending action binds `Cancel` in its own key context. The song list's handler clears the selection. GPUI dispatches to the innermost context, so the pending action is cancelled first.

**Layout.** GPUI matches ⌘ bindings on the typed character, which follows the visible layout. Bare keys stay with `keyboard/`'s position mapping.

## Risks / Trade-offs

- [gpui-kit text inputs may not dispatch the standard edit actions] → check first. If they don't, bind the Edit menu to the input's own actions.
- [⌘W with a single window quits the app] → acceptable. It matches the current close behaviour.
- [Up/down already move the list on New songs] → the app-wide list actions call the same state methods, so the screen keeps one behaviour.

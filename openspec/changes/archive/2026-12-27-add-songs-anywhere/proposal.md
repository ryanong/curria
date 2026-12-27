# Proposal

## Why

A song can only be added to the set that is open, by dragging or with its add button. Putting a song in another set, or giving it a tag from a list, means leaving what the user is doing.

## What Changes

- Songs can be dropped on any set, personal tag or saved sound tag in the sidebar, without leaving the open screen.
- Right-clicking a song opens a menu: Copy, Add personal tag, Add sound tag and Add to set. Each "Add" opens a side menu with a search box and the 10 used latest.
- ⌘C copies the selected song and ⌘V pastes it into the open set or tag.
- A message confirms each of these, with Undo.

Rows in the Library and on tag screens still have no buttons.

## Capabilities

### New Capabilities
- `song-actions`: adding a song to a set or tag from wherever it is listed, by dropping, from its menu or by pasting, and undoing it.

### Modified Capabilities
- `sets`: a song can be dropped on a set in the sidebar, open or not.

## Impact

- Library: adding a song to a stored set, taking it out again, restoring a sound tag's switch, and a migration for when sets and sound tags were last changed.
- `curria-gui`: `ui/sidebar.rs`, `ui/song_list.rs`, `ui/name_matches.rs`, `ui/narrow_song_row.rs`, `ui/set_panel.rs`, `ui/main_window.rs`, `ui/shortcuts.rs`, `state/notices.rs`, `state/set_panel.rs`, `workers/query_worker.rs`.
- Build after `organise-sidebar` and before `browse-by-artist`, which adds Go to artist and Go to album to the menu.
